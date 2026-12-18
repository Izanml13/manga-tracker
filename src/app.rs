use leptos::prelude::*;
use leptos_meta::{provide_meta_context, MetaTags, Stylesheet, Title};
use leptos_router::{
    components::{Route, Router, Routes},
    StaticSegment,
};

/// HTML que envuelve la app. Solo se ejecuta en el servidor (SSR).
pub fn shell(options: LeptosOptions) -> impl IntoView {
    view! {
        <!DOCTYPE html>
        <html lang="es">
            <head>
                <meta charset="utf-8"/>
                <meta name="viewport" content="width=device-width, initial-scale=1"/>
                <AutoReload options=options.clone() />
                <HydrationScripts options/>
                <MetaTags/>
            </head>
            <body>
                <App/>
            </body>
        </html>
    }
}

/// Una serie de manga que sigues.
/// En la fase 2 esto vendrá de Postgres; de momento son datos fijos.
#[derive(Clone, Debug, PartialEq)]
pub struct Serie {
    pub id: u32,
    pub titulo: String,
    pub total_capitulos: u32,
    pub leidos: u32,
}

fn series_de_ejemplo() -> Vec<Serie> {
    vec![
        Serie { id: 1, titulo: "Berserk".into(), total_capitulos: 380, leidos: 120 },
        Serie { id: 2, titulo: "Vagabond".into(), total_capitulos: 327, leidos: 327 },
        Serie { id: 3, titulo: "Chainsaw Man".into(), total_capitulos: 200, leidos: 15 },
    ]
}

#[component]
pub fn App() -> impl IntoView {
    provide_meta_context();

    view! {
        <Stylesheet id="leptos" href="/pkg/manga-tracker.css"/>
        <Title text="Manga Tracker"/>

        <Router>
            <header class="cabecera">
                <h1>"墨 Manga Tracker"</h1>
                <p class="sub">"Leptos + Axum · todo en Rust"</p>
            </header>
            <main>
                <Routes fallback=|| "Página no encontrada.".into_view()>
                    <Route path=StaticSegment("") view=HomePage/>
                </Routes>
            </main>
        </Router>
    }
}

#[component]
fn HomePage() -> impl IntoView {
    view! {
        <section class="lista">
            <For
                each=series_de_ejemplo
                key=|s| s.id
                children=|serie| view! { <TarjetaSerie serie/> }
            />
        </section>
    }
}

/// Tarjeta de una serie con su progreso.
/// `leidos` es una señal: al cambiarla, solo se repinta lo que depende de ella
/// (no hay virtual DOM como en React).
#[component]
fn TarjetaSerie(serie: Serie) -> impl IntoView {
    let total = serie.total_capitulos;
    let leidos = RwSignal::new(serie.leidos);

    // Valor derivado: se recalcula solo cuando cambia `leidos`.
    let porcentaje = move || leidos.get() * 100 / total;
    let completada = move || leidos.get() >= total;

    let leer_uno = move |_| leidos.update(|n| *n = (*n + 1).min(total));
    let quitar_uno = move |_| leidos.update(|n| *n = n.saturating_sub(1));

    view! {
        <article class="tarjeta" class:completada=completada>
            <h2>{serie.titulo}</h2>
            <div class="barra">
                <div class="relleno" style:width=move || format!("{}%", porcentaje())></div>
            </div>
            <p class="progreso">
                {leidos} " / " {total} " capítulos (" {porcentaje} "%)"
            </p>
            <div class="botones">
                <button on:click=quitar_uno>"−1"</button>
                <button on:click=leer_uno disabled=completada>"+1 leído"</button>
            </div>
        </article>
    }
}
