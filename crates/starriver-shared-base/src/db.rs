/// sql executor
pub trait Executor {}

/// an executor that can create transactions
pub trait Connection: Executor {
    type Error: std::error::Error;
    type Transaction: Transaction<Error = Self::Error>;

    fn begin(&self) -> impl Future<Output = Result<Self::Transaction, Self::Error>>;
}

/// an executor that can commit or rollback transactions
pub trait Transaction: Executor {
    type Error: std::error::Error;

    fn commit(self) -> impl Future<Output = Result<(), Self::Error>>;
    fn rollback(self) -> impl Future<Output = Result<(), Self::Error>>;
}

//////////////////////////////////////////////////////////////////////////////////////

/// 各限界上下文的错误类型实现它：把“事务基础设施失败”映射为自己的内部错误。
///
/// 事务失败（begin/commit）不属于任何上下文的公开错误语义，
/// 由各上下文自行决定映射到哪个变体（通常是不暴露细节的内部错误）。
pub trait TxError: Sized {
    /// `operation` 为 `"begin"` / `"commit"`，`err` 为底层连接错误（可利用 `source()` 链）。
    fn from_tx_error(operation: &'static str, err: &dyn std::error::Error) -> Self;

    /// 回滚失败时的通知（默认忽略）
    ///
    /// 此时业务已经有一个原始错误，回滚失败不应覆盖它，仅提供回滚错误的可选处理
    #[allow(unused_variables)]
    fn on_rollback_error(err: &dyn std::error::Error) {}
}

/// 在事务中执行 `f`：成功提交，失败回滚。
///
/// 事务边界样板只在这里出现；错误变体由 `E: TxError` 决定。
///
/// # 约定：闭包内只通过 `tx` 访问持久化
///
/// 闭包捕获调用方的 `&self`，而 `self` 上的 `Connection` 在同一作用域内仍然可达，
/// 所以下面这种写法能通过编译，但读到的数据在事务之外：
///
/// ```ignore
/// with_transaction(&self.conn, async |tx| {
///     self.repo.update(tx, revision).await?;
///     self.query.find_detail(&self.conn, id).await // 错误：脱离事务边界
/// })
/// ```
///
/// 类型系统无法禁止（闭包环境里既有 `self` 也有外层 `conn`），只能靠约定：
/// 事务体内只用 `tx`；事务外的读（例如提交后回读）放在 `with_transaction(...).await?` 之后。
pub async fn with_transaction<Conn, T, F, E>(conn: &Conn, f: F) -> Result<T, E>
where
    Conn: Connection,
    E: TxError,
    F: AsyncFnOnce(&Conn::Transaction) -> Result<T, E>,
{
    let tx = conn
        .begin()
        .await
        .map_err(|e| E::from_tx_error("begin", &e))?;

    match f(&tx).await {
        Ok(value) => {
            tx.commit()
                .await
                .map_err(|e| E::from_tx_error("commit", &e))?;
            Ok(value)
        }
        Err(e) => {
            if let Err(rb) = tx.rollback().await {
                E::on_rollback_error(&rb);
            }
            Err(e)
        }
    }
}

//////////////////////////////////////////////////////////////////////////////////////

pub struct Revision<T: Clone> {
    /// 变更前（原始、旧版本）
    original: T,
    /// 变更后（当前、新版本）
    modified: T,
}

impl<T> Revision<T>
where
    T: Clone,
{
    pub fn new(original: T, modified: T) -> Self {
        Self { original, modified }
    }

    pub fn into_original(self) -> T {
        self.original
    }

    pub fn into_modified(self) -> T {
        self.modified
    }

    pub fn into_parts(self) -> (T, T) {
        (self.original, self.modified)
    }
}

#[cfg(test)]
mod with_transaction_tests {
    use super::*;
    use std::{
        fmt::{self, Display},
        future::Future,
        sync::{
            Arc,
            atomic::{AtomicUsize, Ordering},
        },
        task::{Context, Poll, Waker},
    };

    #[derive(Debug, PartialEq, Eq)]
    struct TestError(&'static str);

    impl TxError for TestError {
        fn from_tx_error(operation: &'static str, _err: &dyn std::error::Error) -> Self {
            Self(operation)
        }
    }

    #[derive(Debug)]
    struct FakeDbError;

    impl Display for FakeDbError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("fake db error")
        }
    }

    impl std::error::Error for FakeDbError {}

    #[derive(Default)]
    struct Counters {
        committed: AtomicUsize,
        rolled_back: AtomicUsize,
    }

    struct FakeConnection {
        counters: Arc<Counters>,
        fail_begin: bool,
        fail_commit: bool,
        fail_rollback: bool,
    }

    struct FakeTransaction {
        counters: Arc<Counters>,
        fail_commit: bool,
        fail_rollback: bool,
    }

    impl Executor for FakeConnection {}
    impl Executor for FakeTransaction {}

    impl Connection for FakeConnection {
        type Error = FakeDbError;
        type Transaction = FakeTransaction;

        async fn begin(&self) -> Result<Self::Transaction, Self::Error> {
            if self.fail_begin {
                return Err(FakeDbError);
            }
            Ok(FakeTransaction {
                counters: self.counters.clone(),
                fail_commit: self.fail_commit,
                fail_rollback: self.fail_rollback,
            })
        }
    }

    impl Transaction for FakeTransaction {
        type Error = FakeDbError;

        async fn commit(self) -> Result<(), Self::Error> {
            if self.fail_commit {
                return Err(FakeDbError);
            }
            self.counters.committed.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }

        async fn rollback(self) -> Result<(), Self::Error> {
            if self.fail_rollback {
                return Err(FakeDbError);
            }
            self.counters.rolled_back.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }
    }

    fn fake_conn(
        fail_begin: bool,
        fail_commit: bool,
        fail_rollback: bool,
    ) -> (FakeConnection, Arc<Counters>) {
        let counters = Arc::new(Counters::default());
        (
            FakeConnection {
                counters: counters.clone(),
                fail_begin,
                fail_commit,
                fail_rollback,
            },
            counters,
        )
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

    #[test]
    fn commits_on_success() {
        let (conn, counters) = fake_conn(false, false, false);
        let result = block_on(with_transaction(&conn, async |_tx| Ok::<_, TestError>(42)));
        assert_eq!(result, Ok(42));
        assert_eq!(counters.committed.load(Ordering::SeqCst), 1);
        assert_eq!(counters.rolled_back.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn rolls_back_and_keeps_original_error() {
        let (conn, counters) = fake_conn(false, false, false);
        let result = block_on(with_transaction(&conn, async |_tx| {
            Err::<u8, _>(TestError("business"))
        }));
        assert_eq!(result, Err(TestError("business")));
        assert_eq!(counters.committed.load(Ordering::SeqCst), 0);
        assert_eq!(counters.rolled_back.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn maps_begin_failure() {
        let (conn, counters) = fake_conn(true, false, false);
        let result = block_on(with_transaction(&conn, async |_tx| Ok::<_, TestError>(())));
        assert_eq!(result, Err(TestError("begin")));
        assert_eq!(counters.committed.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn maps_commit_failure() {
        let (conn, counters) = fake_conn(false, true, false);
        let result = block_on(with_transaction(&conn, async |_tx| Ok::<_, TestError>(())));
        assert_eq!(result, Err(TestError("commit")));
        assert_eq!(counters.committed.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn rollback_failure_does_not_override_original_error() {
        let (conn, counters) = fake_conn(false, false, true);
        let result = block_on(with_transaction(&conn, async |_tx| {
            Err::<u8, _>(TestError("business"))
        }));
        assert_eq!(result, Err(TestError("business")));
        assert_eq!(counters.rolled_back.load(Ordering::SeqCst), 0);
    }
}
