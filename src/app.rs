use std::collections::BTreeSet;

use crate::series::{
    listar_series, obtener_serie, AlternarCapitulo, AnadirSerie, BorrarSerie, CambiarLeidos,
    MarcarHasta, Serie, SerieDetalle,
};
use leptos::prelude::*;
use leptos_meta::{provide_meta_context, MetaTags, Stylesheet, Title};
use leptos_router::{
    components::{Route, Router, Routes, A},
    hooks::use_params_map,
    path, SsrMode,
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
                <h1><A href="/">"墨 Manga Tracker"</A></h1>
                <p class="sub">"Leptos + Axum + Postgres · todo en Rust"</p>
            </header>
            <main>
                <Routes fallback=|| view! { <p class="vacio">"Página no encontrada."</p> }>
                    <Route path=path!("/") view=HomePage/>
                    // Async: el servidor espera a los datos antes de enviar el <head>,
                    // así el <title> ya lleva el nombre de la serie (bueno para SEO y pestañas).
                    <Route path=path!("/serie/:id") view=PaginaSerie ssr=SsrMode::Async/>
                </Routes>
            </main>
        </Router>
    }
}

/// Quita el prefijo técnico que añade Leptos a los mensajes de error.
fn mensaje(e: &ServerFnError) -> String {
    e.to_string().replace("error running server function: ", "")
}

/// Barra de progreso reutilizable.
#[component]
fn Barra(#[prop(into)] porcentaje: Signal<i32>) -> impl IntoView {
    view! {
        <div class="barra">
            <div class="relleno" style:width=move || format!("{}%", porcentaje.get())></div>
        </div>
    }
}

// ---- Lista de series -----------------------------------------------------------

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

    let error_anadir = move || {
        anadir
            .value()
            .get()
            .and_then(|r| r.err())
            .map(|e| mensaje(&e))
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
                        Err(e) => view! { <p class="error">{mensaje(&e)}</p> }.into_any(),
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

    let porcentaje = Signal::derive(move || leidos.get() * 100 / total);
    let completada = move || leidos.get() >= total;

    let mover = move |delta: i32| {
        // Actualización optimista: cambiamos ya y el servidor confirma después.
        leidos.update(|n| *n = (*n + delta).clamp(0, total));
        cambiar.dispatch(CambiarLeidos { id, delta });
    };

    view! {
        <article class="tarjeta" class:completada=completada>
            <div class="titulo">
                <h2><A href=format!("/serie/{id}")>{serie.titulo}</A></h2>
                <button
                    class="borrar"
                    title="Quitar de la lista"
                    on:click=move |_| { borrar.dispatch(BorrarSerie { id }); }
                >"✕"</button>
            </div>
            <Barra porcentaje/>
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

// ---- Detalle de una serie ------------------------------------------------------

#[component]
fn PaginaSerie() -> impl IntoView {
    let params = use_params_map();
    // El id viene de la URL como texto: lo convertimos a número (o None si no lo es).
    let id = move || params.read().get("id").and_then(|s| s.parse::<i32>().ok());

    let detalle = Resource::new(id, |id| async move {
        match id {
            Some(id) => obtener_serie(id).await,
            None => Err(ServerFnError::new("Id de serie no válido")),
        }
    });

    view! {
        <p class="volver"><A href="/">"← Volver a la lista"</A></p>
        <Transition fallback=|| view! { <p class="cargando">"Cargando…"</p> }>
            {move || Suspend::new(async move {
                match detalle.await {
                    Ok(d) => view! { <DetalleSerie detalle=d/> }.into_any(),
                    Err(e) => view! { <p class="error">{mensaje(&e)}</p> }.into_any(),
                }
            })}
        </Transition>
    }
}

#[component]
fn DetalleSerie(detalle: SerieDetalle) -> impl IntoView {
    let SerieDetalle {
        serie,
        capitulos_leidos,
    } = detalle;
    let serie_id = serie.id;
    let total = serie.total_capitulos;

    // Conjunto de capítulos leídos. BTreeSet = ordenado y sin duplicados.
    let leidos: RwSignal<BTreeSet<i32>> = RwSignal::new(capitulos_leidos.into_iter().collect());

    let alternar = ServerAction::<AlternarCapitulo>::new();
    let hasta = ServerAction::<MarcarHasta>::new();

    // Si el servidor dice algo distinto de lo que pusimos de forma optimista, manda el servidor.
    Effect::new(move |_| {
        if let Some(Ok(leido)) = alternar.value().get() {
            if let Some(AlternarCapitulo { numero, .. }) = alternar.input().get_untracked() {
                leidos.update(|set| {
                    if leido {
                        set.insert(numero);
                    } else {
                        set.remove(&numero);
                    }
                });
            }
        }
    });

    let error = move || {
        alternar
            .value()
            .get()
            .and_then(|r| r.err())
            .or_else(|| hasta.value().get().and_then(|r| r.err()))
            .map(|e| mensaje(&e))
    };

    let cuantos = move || leidos.with(|s| s.len() as i32);
    let porcentaje = Signal::derive(move || cuantos() * 100 / total);
    let siguiente = move || (1..=total).find(|n| !leidos.with(|s| s.contains(n)));

    let pulsar = move |numero: i32, shift: bool| {
        if shift {
            // Shift+clic: marcar del 1 hasta este.
            leidos.update(|set| set.extend(1..=numero));
            hasta.dispatch(MarcarHasta { serie_id, numero });
        } else {
            leidos.update(|set| {
                if !set.remove(&numero) {
                    set.insert(numero);
                }
            });
            alternar.dispatch(AlternarCapitulo { serie_id, numero });
        }
    };

    view! {
        <Title text=format!("{} · Manga Tracker", serie.titulo)/>
        <section class="detalle">
            <h2>{serie.titulo}</h2>
            <Barra porcentaje/>
            <p class="progreso">
                {cuantos} " / " {total} " capítulos (" {porcentaje} "%) · "
                {move || match siguiente() {
                    Some(n) => format!("siguiente: cap. {n}"),
                    None => "¡completada!".to_string(),
                }}
            </p>
            <p class="ayuda">"Clic: marcar / desmarcar · Shift + clic: marcar todos hasta ese"</p>
            <p class="error">{error}</p>

            <div class="capitulos">
                {(1..=total).map(|n| {
                    let leido = move || leidos.with(|s| s.contains(&n));
                    view! {
                        <button
                            class="cap"
                            class:leido=leido
                            class:siguiente=move || siguiente() == Some(n)
                            on:click=move |ev| pulsar(n, ev.shift_key())
                        >{n}</button>
                    }
                }).collect_view()}
            </div>
        </section>
    }
}
