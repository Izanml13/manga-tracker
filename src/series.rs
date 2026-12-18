//! Modelo `Serie` y las *server functions* que la leen y modifican.
//!
//! Cada `#[server]` se compila de dos formas:
//! - en el servidor (feature `ssr`): el cuerpo real, con acceso a Postgres;
//! - en el navegador (WASM): un stub que hace POST a `/api/...` y deserializa la respuesta.
//! Por eso el frontend las llama como funciones normales y los tipos son los mismos en ambos lados.

use leptos::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ssr", derive(sqlx::FromRow))]
pub struct Serie {
    pub id: i32,
    pub titulo: String,
    pub total_capitulos: i32,
    pub leidos: i32,
}

/// Saca el pool de conexiones del contexto (lo mete `main.rs`).
#[cfg(feature = "ssr")]
fn pool() -> Result<sqlx::PgPool, ServerFnError> {
    use_context::<sqlx::PgPool>()
        .ok_or_else(|| ServerFnError::new("No hay pool de Postgres en el contexto"))
}

#[server(endpoint = "listar_series")]
pub async fn listar_series() -> Result<Vec<Serie>, ServerFnError> {
    // `query_as!` comprueba esta SQL contra la base de datos AL COMPILAR:
    // si cambias `titulo` por `nombre`, el proyecto no compila.
    let series = sqlx::query_as!(
        Serie,
        "SELECT id, titulo, total_capitulos, leidos FROM series ORDER BY creado_en, id"
    )
    .fetch_all(&pool()?)
    .await?;
    Ok(series)
}

#[server(endpoint = "anadir_serie")]
pub async fn anadir_serie(titulo: String, total_capitulos: i32) -> Result<(), ServerFnError> {
    let titulo = titulo.trim();
    if titulo.is_empty() {
        return Err(ServerFnError::new("El título no puede estar vacío"));
    }
    if total_capitulos <= 0 {
        return Err(ServerFnError::new("Tiene que tener al menos 1 capítulo"));
    }

    sqlx::query!(
        "INSERT INTO series (titulo, total_capitulos) VALUES ($1, $2)",
        titulo,
        total_capitulos
    )
    .execute(&pool()?)
    .await
    .map_err(|e| match e {
        sqlx::Error::Database(db) if db.is_unique_violation() => {
            ServerFnError::new(format!("«{titulo}» ya está en tu lista"))
        }
        otro => otro.into(),
    })?;
    Ok(())
}

/// Suma `delta` capítulos leídos, sin salirse de 0..=total. Devuelve el nuevo valor.
#[server(endpoint = "cambiar_leidos")]
pub async fn cambiar_leidos(id: i32, delta: i32) -> Result<i32, ServerFnError> {
    let leidos = sqlx::query_scalar!(
        "UPDATE series
            SET leidos = LEAST(GREATEST(leidos + $2, 0), total_capitulos)
          WHERE id = $1
      RETURNING leidos",
        id,
        delta
    )
    .fetch_one(&pool()?)
    .await?;
    Ok(leidos)
}

#[server(endpoint = "borrar_serie")]
pub async fn borrar_serie(id: i32) -> Result<(), ServerFnError> {
    sqlx::query!("DELETE FROM series WHERE id = $1", id)
        .execute(&pool()?)
        .await?;
    Ok(())
}
