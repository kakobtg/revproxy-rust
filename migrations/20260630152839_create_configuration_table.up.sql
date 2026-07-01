-- Add up migration script here
-- migrations/20260630152839_create_configuration_table.up.sql
CREATE TABLE IF NOT EXISTS configuration (
    id INTEGER PRIMARY KEY NOT NULL,
    server_config TEXT NOT NULL,
    tls_config TEXT NOT NULL,
    load_balancer_config TEXT NOT NULL,
    backends TEXT NOT NULL
);
