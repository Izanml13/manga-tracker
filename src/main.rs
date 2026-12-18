#[cfg(feature = "ssr")]
#[tokio::main]
async fn main() {
    use axum::Router;
    use leptos::logging::log;
    use leptos::prelude::*;
    use leptos_axum::{generate_route_list, LeptosRoutes};
    use manga_tracker::app::*;

    // Lee DATABASE_URL de .env (en producción vendrá del entorno).
    dotenvy::dotenv().ok();
    let database_url = std::env::var("DATABASE_URL").expect("Falta DATABASE_URL");

    let pool = sqlx::postgres::PgPoolOptions::new()
        .max_connections(5)
        .connect(&database_url)
        .await
        .expect("No se pudo conectar a Postgres");

    // Las migraciones se incrustan en el binario al compilar y se aplican al arrancar.
    sqlx::migrate!()
        .run(&pool)
        .await
        .expect("Fallo aplicando migraciones");

    let conf = get_configuration(None).unwrap();
    let addr = conf.leptos_options.site_addr;
    let leptos_options = conf.leptos_options;
    let routes = generate_route_list(App);

    let app = Router::new()
        // El pool se mete en el contexto de cada petición (páginas y server functions).
        .leptos_routes_with_context(
            &leptos_options,
            routes,
            {
                let pool = pool.clone();
                move || provide_context(pool.clone())
            },
            {
                let leptos_options = leptos_options.clone();
                move || shell(leptos_options.clone())
            },
        )
        .fallback(leptos_axum::file_and_error_handler(shell))
        .with_state(leptos_options);

    log!("escuchando en http://{}", &addr);
    let listener = tokio::net::TcpListener::bind(&addr).await.unwrap();
    axum::serve(listener, app.into_make_service())
        .await
        .unwrap();
}

#[cfg(not(feature = "ssr"))]
pub fn main() {
    // En el navegador no hay main: ver `hydrate()` en lib.rs.
}
