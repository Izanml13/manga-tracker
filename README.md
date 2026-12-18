# 墨 Manga Tracker

Tracker de manga **full stack escrito entero en Rust**: servidor, frontend y acceso a base de datos.
Busca series en [Suwayomi](https://github.com/Suwayomi/Suwayomi-Server), las añade con su número real
de capítulos y te deja marcar cuáles has leído.

![CI](https://github.com/Izanml13/manga-tracker/actions/workflows/ci.yml/badge.svg)

## Stack

| Capa | Tecnología |
|---|---|
| Frontend | [Leptos](https://leptos.dev) 0.8: SSR + hidratación en WebAssembly, reactividad con señales |
| Servidor | [Axum](https://github.com/tokio-rs/axum) 0.8 sobre Tokio |
| Base de datos | PostgreSQL 17 con [SQLx](https://github.com/launchbadge/sqlx) (SQL comprobado al compilar) |
| Integración | API GraphQL de Suwayomi con `reqwest` + `serde` |
| Despliegue | Imagen Docker distroless con un único binario |

## Funcionalidades

- Buscar series en Suwayomi (MangaDex) y añadirlas con portada y total de capítulos.
- Lista con progreso, botones +1 / −1 y actualizaciones optimistas.
- Página de detalle por serie (`/serie/:id`) con rejilla de capítulos:
  clic para marcar o desmarcar, **Shift + clic** para marcar todos hasta ese.
- Funciona sin JavaScript para lo básico (los formularios son `<form>` reales).

## Cómo funciona

```
src/
├── main.rs      Servidor Axum: pool de Postgres, migraciones, rutas, proxy de portadas
├── app.rs       Componentes Leptos (se compilan para servidor y para navegador)
├── series.rs    Modelos y server functions (#[server]): la "API" sin escribir una API
└── suwayomi.rs  Cliente GraphQL de Suwayomi (solo servidor)
migrations/      Esquema SQL; se incrustan en el binario y se aplican al arrancar
.sqlx/           Metadatos de las consultas para compilar sin base de datos (CI, Docker)
```

Las **server functions** (`#[server] async fn ...`) se compilan dos veces: en el servidor ejecutan
la consulta real; en el navegador se convierten en un `fetch` a `/api/<nombre>`. El frontend las llama
como funciones normales con los mismos tipos, sin capa REST ni tipos duplicados.

## Desarrollo

Requisitos: Rust estable, el target `wasm32-unknown-unknown`, `cargo-leptos`, `sqlx-cli` y Docker
(OrbStack). Suwayomi corriendo en `localhost:4567` para el buscador.

```bash
cp .env.example .env
docker compose up -d db     # solo Postgres
cargo leptos watch          # http://localhost:3000 con recarga en caliente
```

Si cambias alguna consulta SQL, regenera los metadatos offline antes de hacer commit:

```bash
cargo sqlx prepare -- --features ssr
```

## Producción

```bash
docker compose up -d --build    # Postgres + app en http://localhost:8080
```

## Números (MacBook Air M5, OrbStack)

| Métrica | Valor |
|---|---|
| Imagen Docker | 79,5 MB (distroless) |
| Binario del servidor | 17,5 MB |
| WASM del frontend | 305 KB con gzip |
| RAM en reposo | ~5 MB |
| RAM tras 5.000 peticiones | ~15 MB |
| Arranque hasta primera respuesta | ~36 ms |
| Rendimiento (`ab -n 5000 -c 50`, SSR + consulta a Postgres) | ~5.400 req/s, p99 14 ms |
