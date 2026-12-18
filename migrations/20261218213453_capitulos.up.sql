-- Cada capítulo leído es una fila. El contador `series.leidos` pasa a calcularse.
CREATE TABLE capitulos_leidos (
    serie_id INTEGER     NOT NULL REFERENCES series(id) ON DELETE CASCADE,
    numero   INTEGER     NOT NULL CHECK (numero > 0),
    leido_en TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (serie_id, numero)
);

-- Pasar los contadores actuales a filas: si llevabas 120, se marcan del 1 al 120.
INSERT INTO capitulos_leidos (serie_id, numero)
SELECT s.id, n
  FROM series s
 CROSS JOIN LATERAL generate_series(1, s.leidos) AS n;

ALTER TABLE series DROP COLUMN leidos;
