# ---- Etapa 1: compilar ---------------------------------------------------------
# trixie (Debian 13): el wasm-bindgen precompilado necesita glibc >= 2.38
FROM rust:1-trixie AS builder

# cargo-binstall descarga binarios ya compilados (mucho más rápido que cargo install).
RUN curl -L --proto '=https' --tlsv1.2 -sSf \
      https://raw.githubusercontent.com/cargo-bins/cargo-binstall/main/install-from-binstall-release.sh | bash \
 && cargo binstall -y cargo-leptos \
 && rustup target add wasm32-unknown-unknown

WORKDIR /app
COPY . .

# Sin base de datos durante el build: SQLx usa las consultas guardadas en .sqlx/
ENV SQLX_OFFLINE=true
# Cachés de BuildKit: las dependencias no se recompilan en cada build.
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/app/target,id=manga-target \
    cargo leptos build --release \
 && mkdir -p /out \
 && cp target/release/manga-tracker /out/ \
 && cp -r target/site /out/site

# ---- Etapa 2: imagen final (solo el binario y los estáticos) ---------------------
# distroless: solo glibc y certificados, sin shell ni gestor de paquetes.
FROM gcr.io/distroless/cc-debian13:nonroot

WORKDIR /app
COPY --from=builder /out/manga-tracker ./manga-tracker
COPY --from=builder /out/site ./site
COPY --from=builder /app/Cargo.toml ./Cargo.toml

ENV LEPTOS_OUTPUT_NAME=manga-tracker \
    LEPTOS_SITE_ROOT=site \
    LEPTOS_SITE_PKG_DIR=pkg \
    LEPTOS_SITE_ADDR=0.0.0.0:8080 \
    LEPTOS_ENV=PROD \
    RUST_LOG=info

USER nonroot
EXPOSE 8080
CMD ["./manga-tracker"]
