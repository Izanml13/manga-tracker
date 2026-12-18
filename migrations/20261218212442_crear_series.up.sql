CREATE TABLE series (
    id              SERIAL PRIMARY KEY,
    titulo          TEXT        NOT NULL UNIQUE,
    total_capitulos INTEGER     NOT NULL CHECK (total_capitulos > 0),
    leidos          INTEGER     NOT NULL DEFAULT 0
                    CHECK (leidos >= 0 AND leidos <= total_capitulos),
    creado_en       TIMESTAMPTZ NOT NULL DEFAULT now()
);

INSERT INTO series (titulo, total_capitulos, leidos) VALUES
    ('Berserk', 380, 120),
    ('Vagabond', 327, 327),
    ('Chainsaw Man', 200, 15);
