//! Modelos y *server functions* de series y capítulos.
//!
//! Cada `#[server]` se compila de dos formas:
//! - en el servidor (feature `ssr`): el cuerpo real, con acceso a Postgres;
//! - en el navegador (WASM): un stub que hace POST a `/api/...` y deserializa la respuesta.
//!
//! Por eso el frontend las llama como funciones normales y los tipos son los mismos en ambos lados.

use leptos::prelude::*;
use serde::{Deserialize, Serialize};

/// Resumen de una serie para la lista principal.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Serie {
    pub id: i32,
    pub titulo: String,
    pub total_capitulos: i32,
    pub leidos: i32,
    /// Id del manga en Suwayomi, si se añadió desde ahí (sirve para la portada).
    pub suwayomi_id: Option<i32>,
}

/// Serie con el detalle de qué capítulos concretos están leídos.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SerieDetalle {
    pub serie: Serie,
    /// Números de capítulo leídos, ordenados.
    pub capitulos_leidos: Vec<i32>,
}

/// Saca el pool de conexiones del contexto (lo mete `main.rs`).
#[cfg(feature = "ssr")]
fn pool() -> Result<sqlx::PgPool, ServerFnError> {
    use_context::<sqlx::PgPool>()
        .ok_or_else(|| ServerFnError::new("No hay pool de Postgres en el contexto"))
}

#[server(endpoint = "listar_series")]
pub async fn listar_series() -> Result<Vec<Serie>, ServerFnError> {
    // `query_as!` comprueba esta SQL contra la base de datos AL COMPILAR.
    // El `as "leidos!"` le dice a SQLx que count(*) nunca es NULL (si no, sería Option<i64>).
    let series = sqlx::query_as!(
        Serie,
        r#"SELECT s.id, s.titulo, s.total_capitulos,
                  (SELECT count(*) FROM capitulos_leidos c WHERE c.serie_id = s.id)::int AS "leidos!", s.suwayomi_id
             FROM series s
            ORDER BY s.creado_en, s.id"#
    )
    .fetch_all(&pool()?)
    .await?;
    Ok(series)
}

#[server(endpoint = "obtener_serie")]
pub async fn obtener_serie(id: i32) -> Result<SerieDetalle, ServerFnError> {
    let pool = pool()?;

    let serie = sqlx::query_as!(
        Serie,
        r#"SELECT s.id, s.titulo, s.total_capitulos,
                  (SELECT count(*) FROM capitulos_leidos c WHERE c.serie_id = s.id)::int AS "leidos!", s.suwayomi_id
             FROM series s
            WHERE s.id = $1"#,
        id
    )
    .fetch_optional(&pool)
    .await?
    .ok_or_else(|| ServerFnError::new("Esa serie no existe"))?;

    let capitulos_leidos = sqlx::query_scalar!(
        "SELECT numero FROM capitulos_leidos WHERE serie_id = $1 ORDER BY numero",
        id
    )
    .fetch_all(&pool)
    .await?;

    Ok(SerieDetalle {
        serie,
        capitulos_leidos,
    })
}

/// Un resultado de búsqueda en Suwayomi.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ResultadoBusqueda {
    pub suwayomi_id: i32,
    pub titulo: String,
    /// Si ya está en tu lista (para no ofrecer añadirla otra vez).
    pub en_lista: bool,
}

#[cfg(feature = "ssr")]
fn suwayomi() -> Result<crate::suwayomi::Suwayomi, ServerFnError> {
    use_context::<crate::suwayomi::Suwayomi>()
        .ok_or_else(|| ServerFnError::new("No hay cliente de Suwayomi en el contexto"))
}

#[server(endpoint = "buscar_suwayomi")]
pub async fn buscar_suwayomi(texto: String) -> Result<Vec<ResultadoBusqueda>, ServerFnError> {
    let texto = texto.trim();
    if texto.len() < 2 {
        return Ok(vec![]);
    }

    let encontrados = suwayomi()?
        .buscar(texto)
        .await
        .map_err(ServerFnError::new)?;

    // Una sola consulta para saber cuáles ya están en la lista.
    let ids: Vec<i32> = encontrados.iter().map(|m| m.id).collect();
    let ya_en_lista = sqlx::query_scalar!(
        r#"SELECT suwayomi_id AS "id!" FROM series WHERE suwayomi_id = ANY($1)"#,
        &ids
    )
    .fetch_all(&pool()?)
    .await?;

    Ok(encontrados
        .into_iter()
        .take(12)
        .map(|m| ResultadoBusqueda {
            en_lista: ya_en_lista.contains(&m.id),
            suwayomi_id: m.id,
            titulo: m.title,
        })
        .collect())
}

/// Añade una serie de Suwayomi con su número real de capítulos.
#[server(endpoint = "anadir_desde_suwayomi")]
pub async fn anadir_desde_suwayomi(suwayomi_id: i32, titulo: String) -> Result<(), ServerFnError> {
    let total = suwayomi()?
        .total_capitulos(suwayomi_id)
        .await
        .map_err(ServerFnError::new)?;
    if total < 1 {
        return Err(ServerFnError::new(format!(
            "«{titulo}» no tiene capítulos en esta fuente"
        )));
    }

    sqlx::query!(
        "INSERT INTO series (titulo, total_capitulos, suwayomi_id) VALUES ($1, $2, $3)",
        titulo,
        total,
        suwayomi_id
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

/// Botones +1 / −1 de la lista: +1 marca el primer capítulo sin leer,
/// −1 desmarca el último leído. Devuelve cuántos hay leídos ahora.
#[server(endpoint = "cambiar_leidos")]
pub async fn cambiar_leidos(id: i32, delta: i32) -> Result<i32, ServerFnError> {
    let pool = pool()?;

    if delta > 0 {
        sqlx::query!(
            "INSERT INTO capitulos_leidos (serie_id, numero)
             SELECT s.id, n
               FROM series s, generate_series(1, s.total_capitulos) AS n
              WHERE s.id = $1
                AND n NOT IN (SELECT numero FROM capitulos_leidos WHERE serie_id = $1)
              ORDER BY n
              LIMIT 1",
            id
        )
        .execute(&pool)
        .await?;
    } else if delta < 0 {
        sqlx::query!(
            "DELETE FROM capitulos_leidos
              WHERE serie_id = $1
                AND numero = (SELECT max(numero) FROM capitulos_leidos WHERE serie_id = $1)",
            id
        )
        .execute(&pool)
        .await?;
    }

    contar_leidos(&pool, id).await
}

/// Marca o desmarca un capítulo concreto. Devuelve si ha quedado leído.
#[server(endpoint = "alternar_capitulo")]
pub async fn alternar_capitulo(serie_id: i32, numero: i32) -> Result<bool, ServerFnError> {
    let pool = pool()?;
    comprobar_numero(&pool, serie_id, numero).await?;

    // Intentamos borrarlo: si había fila, estaba leído y ahora no.
    let borrado = sqlx::query!(
        "DELETE FROM capitulos_leidos WHERE serie_id = $1 AND numero = $2",
        serie_id,
        numero
    )
    .execute(&pool)
    .await?
    .rows_affected();

    if borrado > 0 {
        return Ok(false);
    }

    sqlx::query!(
        "INSERT INTO capitulos_leidos (serie_id, numero) VALUES ($1, $2) ON CONFLICT DO NOTHING",
        serie_id,
        numero
    )
    .execute(&pool)
    .await?;
    Ok(true)
}

/// Marca como leídos todos los capítulos del 1 al `numero` (los que falten).
#[server(endpoint = "marcar_hasta")]
pub async fn marcar_hasta(serie_id: i32, numero: i32) -> Result<i32, ServerFnError> {
    let pool = pool()?;
    comprobar_numero(&pool, serie_id, numero).await?;

    sqlx::query!(
        "INSERT INTO capitulos_leidos (serie_id, numero)
         SELECT $1, n FROM generate_series(1, $2::int) AS n
         ON CONFLICT DO NOTHING",
        serie_id,
        numero
    )
    .execute(&pool)
    .await?;

    contar_leidos(&pool, serie_id).await
}

#[server(endpoint = "borrar_serie")]
pub async fn borrar_serie(id: i32) -> Result<(), ServerFnError> {
    // ON DELETE CASCADE se lleva también sus capítulos leídos.
    sqlx::query!("DELETE FROM series WHERE id = $1", id)
        .execute(&pool()?)
        .await?;
    Ok(())
}

// ---- Ayudantes solo de servidor ------------------------------------------------

#[cfg(feature = "ssr")]
async fn contar_leidos(pool: &sqlx::PgPool, serie_id: i32) -> Result<i32, ServerFnError> {
    let n = sqlx::query_scalar!(
        r#"SELECT count(*)::int AS "n!" FROM capitulos_leidos WHERE serie_id = $1"#,
        serie_id
    )
    .fetch_one(pool)
    .await?;
    Ok(n)
}

/// Comprueba que la serie existe y que `numero` está entre 1 y su total.
#[cfg(feature = "ssr")]
async fn comprobar_numero(
    pool: &sqlx::PgPool,
    serie_id: i32,
    numero: i32,
) -> Result<(), ServerFnError> {
    let total = sqlx::query_scalar!("SELECT total_capitulos FROM series WHERE id = $1", serie_id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| ServerFnError::new("Esa serie no existe"))?;

    if !(1..=total).contains(&numero) {
        return Err(ServerFnError::new(format!(
            "El capítulo {numero} no existe (la serie tiene {total})"
        )));
    }
    Ok(())
}
