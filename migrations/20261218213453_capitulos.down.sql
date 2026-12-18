ALTER TABLE series ADD COLUMN leidos INTEGER NOT NULL DEFAULT 0;
UPDATE series s SET leidos = (SELECT count(*) FROM capitulos_leidos c WHERE c.serie_id = s.id);
DROP TABLE capitulos_leidos;
