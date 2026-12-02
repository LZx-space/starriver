use axum::{extract::State, response::IntoResponse};
use starriver_blogging_application::dto::category_dto::input::{
    CreateOrRenameCategoryCmd, MovePositionCmd,
};
use starriver_shared_infra::{
    extract::{Json, Path},
    middleware::authentication::default_impl::AuthenticatedJwtClaims,
};
use uuid::Uuid;

use crate::{api_error::ApiError, port_in::state::BloggingState};

pub async fn list(state: State<BloggingState>) -> Result<impl IntoResponse, ApiError> {
    let categories = state.category_query_interactor.list().await?;
    Ok(Json(categories))
}

pub async fn create(
    state: State<BloggingState>,
    user: AuthenticatedJwtClaims,
    Json(cmd): Json<CreateOrRenameCategoryCmd>,
) -> Result<impl IntoResponse, ApiError> {
    let created = state
        .category_command_interactor
        .create(user.into(), cmd.name)
        .await?;
    Ok(Json(created))
}

pub async fn rename(
    state: State<BloggingState>,
    user: AuthenticatedJwtClaims,
    Path(id): Path<Uuid>,
    Json(cmd): Json<CreateOrRenameCategoryCmd>,
) -> Result<impl IntoResponse, ApiError> {
    state
        .category_command_interactor
        .rename(user.into(), id, cmd.name)
        .await?;
    Ok(Json(()))
}

pub async fn move_to(
    state: State<BloggingState>,
    user: AuthenticatedJwtClaims,
    Path(id): Path<Uuid>,
    Json(cmd): Json<MovePositionCmd>,
) -> Result<impl IntoResponse, ApiError> {
    state
        .category_command_interactor
        .move_to(user.into(), id, cmd)
        .await?;
    Ok(Json(()))
}

pub async fn delete(
    state: State<BloggingState>,
    user: AuthenticatedJwtClaims,
    Path(id): Path<Uuid>,
) -> Result<impl IntoResponse, ApiError> {
    state
        .category_command_interactor
        .delete(user.into(), id)
        .await?;
    Ok(Json(()))
}
