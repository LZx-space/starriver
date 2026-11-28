use starriver_identity_domain::user::value_object::Email;
use tracing::{error, warn};

use crate::{error::CtxError, port::email_verification_service::EmailVerificationService};

pub struct VerificationCodeFlow<VS> {
    verification_srv: VS,
}

impl<VS> VerificationCodeFlow<VS>
where
    VS: EmailVerificationService,
{
    pub fn new(verification_srv: VS) -> Self {
        Self { verification_srv }
    }

    /// 发码：`should_send` 返回 `true` 才真正发送。
    ///
    /// 永不返回错误，也不区分“不该发”与“查询失败”，以避免枚举；
    /// 极性（注册要求邮箱未被占用、找回要求邮箱已注册）由调用方在闭包里表达。
    pub(crate) async fn send_code<F>(&self, email: &Email, should_send: F)
    where
        F: AsyncFnOnce() -> Result<bool, CtxError>,
    {
        let should = match should_send().await {
            Ok(b) => b,
            Err(e) => {
                error!(email = %email.as_str(), error = %e, "should send failed");
                return;
            }
        };
        if !should {
            warn!(email = %email.as_str(), "skip sending verification code");
            return;
        }
        if let Err(e) = self.verification_srv.send_code(email).await {
            error!(email = %email.as_str(), error = %e, "send verification code failed");
        }
    }

    /// 「验码 → 业务 → 消费码」的唯一编排点。
    ///
    /// - 码不匹配：返回 [`invalid_code_error`]，业务不执行、码不消费；
    /// - 业务返回 `Err`：直接上抛，码不消费（用户可用同一个码重试）；
    /// - 业务成功：消费码；消费失败只记日志，不回滚已成功的业务。
    pub(crate) async fn with_verification_code<T, F>(
        &self,
        email: &Email,
        code: &str,
        business: F,
    ) -> Result<T, CtxError>
    where
        F: AsyncFnOnce() -> Result<T, CtxError>,
    {
        let matched = self.verification_srv.check_code(email, code).await?;
        if !matched {
            return Err(CtxError::InvalidInput(
                "Invalid verification code".to_owned(),
            ));
        }
        let value = business().await?;
        if let Err(e) = self.verification_srv.consume_code(email, code).await {
            error!(email = %email.as_str(), error = %e, "consume verification code failed");
        }
        Ok(value)
    }
}

#[cfg(test)]
mod tests {
    use std::{
        future::Future,
        sync::{
            Arc,
            atomic::{AtomicBool, AtomicUsize, Ordering},
        },
        task::{Context, Poll, Waker},
    };

    use super::*;
    use crate::error::EmailVerificationError;

    struct FakeCodes {
        valid: bool,
        sent: Arc<AtomicUsize>,
        consumed: Arc<AtomicUsize>,
    }

    impl FakeCodes {
        fn new(valid: bool) -> (Self, Arc<AtomicUsize>, Arc<AtomicUsize>) {
            let sent = Arc::new(AtomicUsize::new(0));
            let consumed = Arc::new(AtomicUsize::new(0));
            (
                Self {
                    valid,
                    sent: sent.clone(),
                    consumed: consumed.clone(),
                },
                sent,
                consumed,
            )
        }
    }

    impl EmailVerificationService for FakeCodes {
        async fn send_code(&self, _email_to: &Email) -> Result<(), EmailVerificationError> {
            self.sent.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }

        async fn check_code(
            &self,
            _email_to: &Email,
            _code: &str,
        ) -> Result<bool, EmailVerificationError> {
            Ok(self.valid)
        }

        async fn consume_code(
            &self,
            _email_to: &Email,
            _code: &str,
        ) -> Result<(), EmailVerificationError> {
            self.consumed.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }
    }

    /// 最小 executor：测试用到的 future 永不 pending，无需引入运行时依赖。
    fn block_on<F: Future>(fut: F) -> F::Output {
        let waker = Waker::noop();
        let mut cx = Context::from_waker(waker);
        let mut fut = std::pin::pin!(fut);
        loop {
            if let Poll::Ready(value) = fut.as_mut().poll(&mut cx) {
                return value;
            }
        }
    }

    fn email() -> Email {
        Email::from_persisted("alice@example.com".to_owned())
    }

    #[test]
    fn business_error_does_not_consume_code() {
        let (codes, _, consumed) = FakeCodes::new(true);
        let flow = VerificationCodeFlow::new(codes);

        let result = block_on(flow.with_verification_code(&email(), "123456", async || {
            Err::<(), _>(CtxError::Conflict("username taken".to_owned()))
        }));

        assert!(result.is_err());
        assert_eq!(consumed.load(Ordering::SeqCst), 0, "业务失败时不得消费码");
    }

    #[test]
    fn business_success_consumes_code_once() {
        let (codes, _, consumed) = FakeCodes::new(true);
        let flow = VerificationCodeFlow::new(codes);

        let result = block_on(
            flow.with_verification_code(&email(), "123456", async || Ok::<_, CtxError>(7)),
        );

        assert_eq!(result.ok(), Some(7));
        assert_eq!(consumed.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn invalid_code_skips_business_and_consume() {
        let (codes, _, consumed) = FakeCodes::new(false);
        let flow = VerificationCodeFlow::new(codes);
        let ran = AtomicBool::new(false);

        let result = block_on(flow.with_verification_code(&email(), "000000", async || {
            ran.store(true, Ordering::SeqCst);
            Ok::<_, CtxError>(())
        }));

        assert!(matches!(
            result,
            Err(CtxError::InvalidInput(msg)) if msg == "Invalid verification code"
        ));
        assert!(!ran.load(Ordering::SeqCst), "码无效时业务不得执行");
        assert_eq!(consumed.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn send_code_swallows_should_send_error() {
        let (codes, sent, _) = FakeCodes::new(true);
        let flow = VerificationCodeFlow::new(codes);

        block_on(flow.send_code(&email(), async || Err::<bool, _>(CtxError::Internal)));

        assert_eq!(sent.load(Ordering::SeqCst), 0, "查询失败时不得发码");
    }

    #[test]
    fn send_code_respects_should_send() {
        let (codes, sent, _) = FakeCodes::new(true);
        let flow = VerificationCodeFlow::new(codes);

        block_on(flow.send_code(&email(), async || Ok::<_, CtxError>(false)));
        assert_eq!(sent.load(Ordering::SeqCst), 0);

        block_on(flow.send_code(&email(), async || Ok::<_, CtxError>(true)));
        assert_eq!(sent.load(Ordering::SeqCst), 1);
    }
}
