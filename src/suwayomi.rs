//! Cliente mínimo de la API GraphQL de Suwayomi. Solo existe en el servidor.
//!
//! En vez de generar tipos a partir del esquema, declaramos solo los campos que usamos:
//! serde ignora el resto del JSON, y si falta alguno que pedimos, la deserialización falla
//! con un error claro (no un `undefined` silencioso).

use serde::{de::DeserializeOwned, Deserialize};
use serde_json::{json, Value};

#[derive(Clone)]
pub struct Suwayomi {
    http: reqwest::Client,
    base: String,
    fuente: String,
}

#[derive(Debug, Deserialize)]
pub struct MangaEncontrado {
    pub id: i32,
    pub title: String,
}

/// Envoltorio estándar de una respuesta GraphQL: o `data` o `errors`.
#[derive(Deserialize)]
struct Respuesta<T> {
    data: Option<T>,
    errors: Option<Vec<ErrorGql>>,
}

#[derive(Deserialize)]
struct ErrorGql {
    message: String,
}

impl Suwayomi {
    pub fn desde_entorno() -> Self {
        Self {
            http: reqwest::Client::new(),
            base: std::env::var("SUWAYOMI_URL").unwrap_or_else(|_| "http://localhost:4567".into()),
            fuente: std::env::var("SUWAYOMI_SOURCE")
                .unwrap_or_else(|_| "2499283573021220255".into()),
        }
    }

    pub fn base(&self) -> &str {
        &self.base
    }

    pub fn http(&self) -> &reqwest::Client {
        &self.http
    }

    /// Lanza una consulta y deserializa `data` al tipo `T` que pida quien llama.
    async fn graphql<T: DeserializeOwned>(
        &self,
        query: &str,
        variables: Value,
    ) -> Result<T, String> {
        let respuesta: Respuesta<T> = self
            .http
            .post(format!("{}/api/graphql", self.base))
            .json(&json!({ "query": query, "variables": variables }))
            .send()
            .await
            .map_err(|e| format!("No se pudo contactar con Suwayomi: {e}"))?
            .json()
            .await
            .map_err(|e| format!("Respuesta de Suwayomi inesperada: {e}"))?;

        match (respuesta.data, respuesta.errors) {
            (Some(data), _) => Ok(data),
            (None, Some(errores)) => Err(errores
                .into_iter()
                .map(|e| e.message)
                .collect::<Vec<_>>()
                .join("; ")),
            (None, None) => Err("Suwayomi devolvió una respuesta vacía".into()),
        }
    }

    pub async fn buscar(&self, texto: &str) -> Result<Vec<MangaEncontrado>, String> {
        // Tipos solo para dar forma a esta respuesta concreta.
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Data {
            fetch_source_manga: Pagina,
        }
        #[derive(Deserialize)]
        struct Pagina {
            mangas: Vec<MangaEncontrado>,
        }

        let data: Data = self
            .graphql(
                "mutation Buscar($fuente: LongString!, $texto: String) {
                    fetchSourceManga(input: { source: $fuente, type: SEARCH, page: 1, query: $texto }) {
                        mangas { id title }
                    }
                }",
                json!({ "fuente": self.fuente, "texto": texto }),
            )
            .await?;
        Ok(data.fetch_source_manga.mangas)
    }

    /// Número del último capítulo (redondeado hacia abajo). Los capítulos "0.5" o
    /// extras no cuentan; si la serie no tiene numeración, usamos cuántos hay.
    pub async fn total_capitulos(&self, manga_id: i32) -> Result<i32, String> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Data {
            fetch_chapters: Capitulos,
        }
        #[derive(Deserialize)]
        struct Capitulos {
            chapters: Vec<Capitulo>,
        }
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Capitulo {
            chapter_number: f64,
        }

        let data: Data = self
            .graphql(
                "mutation Capitulos($id: Int!) {
                    fetchChapters(input: { mangaId: $id }) { chapters { chapterNumber } }
                }",
                json!({ "id": manga_id }),
            )
            .await?;

        let capitulos = data.fetch_chapters.chapters;
        let ultimo = capitulos
            .iter()
            .map(|c| c.chapter_number.floor() as i32)
            .max()
            .unwrap_or(0);

        Ok(if ultimo >= 1 {
            ultimo
        } else {
            capitulos.len() as i32
        })
    }
}
