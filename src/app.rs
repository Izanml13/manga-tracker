use crate::series::{
    listar_series, AnadirSerie, BorrarSerie, CambiarLeidos, Serie,
};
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

#[component]
pub fn App() -> impl IntoView {
    provide_meta_context();

    view! {
        <Stylesheet id="leptos" href="/pkg/manga-tracker.css"/>
        <Title text="Manga Tracker"/>

        <Router>
            <header class="cabecera">
                <h1>"墨 Manga Tracker"</h1>
                <p class="sub">"Leptos + Axum + Postgres · todo en Rust"</p>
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
    // Acciones de servidor: cada una envuelve una server function y guarda
    // su estado (pendiente, último resultado...).
    let anadir = ServerAction::<AnadirSerie>::new();
    let borrar = ServerAction::<BorrarSerie>::new();

    // Recurso: se carga en el servidor durante el SSR y se vuelve a pedir
    // cada vez que termina una de esas acciones (`version()` cambia).
    let series = Resource::new(
        move || (anadir.version().get(), borrar.version().get()),
        |_| listar_series(),
    );

    // Error de la última vez que se intentó añadir (si lo hubo).
    let error_anadir = move || {
        anadir
            .value()
            .get()
            .and_then(|r| r.err())
            .map(|e| e.to_string().replace("error running server function: ", ""))
    };

    view! {
        // ActionForm: un <form> normal que llama a la server function.
        // Funciona incluso sin JavaScript (hace POST clásico).
        <ActionForm action=anadir attr:class="formulario">
            <input type="text" name="titulo" placeholder="Título de la serie" required/>
            <input type="number" name="total_capitulos" placeholder="Capítulos" min="1" required/>
            <button type="submit" disabled=move || anadir.pending().get()>"Añadir"</button>
        </ActionForm>
        <p class="error">{error_anadir}</p>

        <Transition fallback=|| view! { <p class="cargando">"Cargando…"</p> }>
            <section class="lista">
                {move || Suspend::new(async move {
                    match series.await {
                        Err(e) => view! { <p class="error">{e.to_string()}</p> }.into_any(),
                        Ok(lista) if lista.is_empty() => {
                            view! { <p class="vacio">"Aún no sigues ninguna serie."</p> }.into_any()
                        }
                        Ok(lista) => lista
                            .into_iter()
                            .map(|serie| view! { <TarjetaSerie serie borrar/> })
                            .collect_view()
                            .into_any(),
                    }
                })}
            </section>
        </Transition>
    }
}

/// Tarjeta de una serie. El número de leídos vive en una señal local para que la
/// barra responda al instante; luego se sincroniza con lo que devuelve el servidor.
#[component]
fn TarjetaSerie(serie: Serie, borrar: ServerAction<BorrarSerie>) -> impl IntoView {
    let id = serie.id;
    let total = serie.total_capitulos;
    let leidos = RwSignal::new(serie.leidos);
    let cambiar = ServerAction::<CambiarLeidos>::new();

    // Cuando el servidor responde, nos quedamos con su valor (la fuente de verdad).
    Effect::new(move |_| {
        if let Some(Ok(valor)) = cambiar.value().get() {
            leidos.set(valor);
        }
    });

    let porcentaje = move || leidos.get() * 100 / total;
    let completada = move || leidos.get() >= total;

    let mover = move |delta: i32| {
        // Actualización optimista: cambiamos ya y el servidor confirma después.
        leidos.update(|n| *n = (*n + delta).clamp(0, total));
        cambiar.dispatch(CambiarLeidos { id, delta });
    };

    view! {
        <article class="tarjeta" class:completada=completada>
            <div class="titulo">
                <h2>{serie.titulo}</h2>
                <button
                    class="borrar"
                    title="Quitar de la lista"
                    on:click=move |_| { borrar.dispatch(BorrarSerie { id }); }
                >"✕"</button>
            </div>
            <div class="barra">
                <div class="relleno" style:width=move || format!("{}%", porcentaje())></div>
            </div>
            <p class="progreso">
                {leidos} " / " {total} " capítulos (" {porcentaje} "%)"
            </p>
            <div class="botones">
                <button on:click=move |_| mover(-1) disabled=move || leidos.get() == 0>"−1"</button>
                <button on:click=move |_| mover(1) disabled=completada>"+1 leído"</button>
            </div>
        </article>
    }
}
