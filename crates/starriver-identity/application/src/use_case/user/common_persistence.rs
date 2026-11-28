use starriver_identity_domain::user::entity::User;
use starriver_shared_base::db::{Connection, Revision, with_transaction};

use crate::{
    error::CtxError,
    port::{security_event_port::SecurityEventPort, user_repository::UserRepository},
};

/// 把聚合变更与它产生的安全事件原子地落库。
///
/// 顺序契约只在这里出现一次：
/// 1. 先取事件（`update` 返回的重建对象事件恒为空）；
/// 2. 再构造 `Revision`；
/// 3. 事件与更新在同一个数据库事务里，审计写失败会让状态变更一起回滚。
pub(crate) async fn save_user<Conn, UR, SEP>(
    conn: &Conn,
    user_repo: &UR,
    event_port: &SEP,
    original: User,
    mut user: User,
) -> Result<User, CtxError>
where
    Conn: Connection,
    UR: UserRepository<Conn::Transaction>,
    SEP: SecurityEventPort<Conn::Transaction>,
{
    let events = user.take_events();
    let revision = Revision::new(original, user);

    with_transaction(conn, async |tx| {
        let updated = user_repo
            .update(tx, revision)
            .await
            .map_err(CtxError::from)?;
        if !events.is_empty() {
            event_port
                .insert_many(tx, events)
                .await
                .map_err(CtxError::from)?;
        }
        Ok(updated)
    })
    .await
}
