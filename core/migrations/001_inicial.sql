-- Esquema inicial. Ver docs/PLAN.md §8.
-- Una vez publicada, una migración NO se modifica: los cambios van en una migración nueva (002_...).

-- Gastos ---------------------------------------------------------------------

CREATE TABLE categoria (
    k      TEXT PRIMARY KEY,           -- clave que se guarda en los movimientos: no cambiarla
    label  TEXT NOT NULL,
    orden  INTEGER NOT NULL,
    activa INTEGER NOT NULL DEFAULT 1
) STRICT;

INSERT INTO categoria (k, label, orden) VALUES
    ('supermercado', 'Supermercado', 1),
    ('comida', 'Comida y delivery', 2),
    ('ocio', 'Ocio y salidas', 3),
    ('futbol', 'Fútbol', 4),
    ('deporte', 'Deporte y gimnasio', 5),
    ('auto', 'Auto', 6),
    ('transporte', 'Transporte', 7),
    ('casa', 'Alquiler y casa', 8),
    ('tarjetas', 'Tarjetas de crédito', 9),
    ('salud', 'Salud y cuidado personal', 10),
    ('tecnologia', 'Tecnología', 11),
    ('ropa', 'Ropa', 12),
    ('regalos', 'Regalos', 13),
    ('viajes', 'Viajes', 14),
    ('deudas', 'Deudas', 15),
    ('varios', 'Varios y efectivo', 16);

CREATE TABLE movimiento (
    id         TEXT PRIMARY KEY,
    kind       TEXT NOT NULL CHECK (kind IN ('ingreso', 'egreso')),
    date       TEXT NOT NULL,           -- AAAA-MM-DD
    type       TEXT NOT NULL,           -- sueldo, ganancia, otros, rescate, impuesto, gasto, inversion
    descr      TEXT NOT NULL DEFAULT '',
    monto_cent INTEGER NOT NULL CHECK (monto_cent > 0),
    calc       TEXT,                    -- la cuenta tal como se escribió: "7.500 + 11.200"
    cat        TEXT REFERENCES categoria (k),
    orden      INTEGER NOT NULL         -- orden de carga: desempata movimientos del mismo día
) STRICT;

CREATE INDEX movimiento_fecha ON movimiento (kind, date);

-- Inversiones ----------------------------------------------------------------

CREATE TABLE cedear_op (
    id              TEXT PRIMARY KEY,
    date            TEXT NOT NULL,
    type            TEXT NOT NULL CHECK (type IN ('buy', 'sell')),
    ticker          TEXT NOT NULL,
    qty             REAL NOT NULL CHECK (qty > 0),
    precio_ars_cent INTEGER NOT NULL CHECK (precio_ars_cent > 0),
    ccl             REAL NOT NULL CHECK (ccl > 0),
    orden           INTEGER NOT NULL
) STRICT;

CREATE TABLE split (
    id     TEXT PRIMARY KEY,
    ticker TEXT NOT NULL,
    date   TEXT NOT NULL,
    factor REAL NOT NULL CHECK (factor > 0)
) STRICT;

CREATE TABLE split_descartado (
    ticker TEXT NOT NULL,
    date   TEXT NOT NULL,
    PRIMARY KEY (ticker, date)
) STRICT;

CREATE TABLE cripto_op (
    id       TEXT PRIMARY KEY,
    date     TEXT NOT NULL,
    type     TEXT NOT NULL CHECK (type IN ('buy', 'sell')),
    asset    TEXT NOT NULL DEFAULT 'BTC',
    qty      REAL NOT NULL CHECK (qty > 0),
    ars_cent INTEGER NOT NULL CHECK (ars_cent > 0),
    cripto   REAL NOT NULL CHECK (cripto > 0),
    ccl      REAL,                      -- puede faltar
    orden    INTEGER NOT NULL
) STRICT;

CREATE TABLE meta_aporte (
    desde TEXT PRIMARY KEY,             -- AAAA-MM
    usd   REAL NOT NULL CHECK (usd >= 0)
) STRICT;

CREATE TABLE objetivo (
    ticker TEXT PRIMARY KEY,
    pct    REAL NOT NULL CHECK (pct > 0 AND pct <= 100)
) STRICT;

CREATE TABLE compra_minima (
    ticker   TEXT PRIMARY KEY,
    cantidad REAL NOT NULL CHECK (cantidad > 0)
) STRICT;

-- Configuración (autoFrom, cryptoRef, btcVia, preferencias...) ----------------

CREATE TABLE config (
    clave TEXT PRIMARY KEY,
    valor TEXT NOT NULL
) STRICT;
