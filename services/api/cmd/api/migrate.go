package main

import (
	"context"
	"fmt"
	"os"

	"github.com/jackc/pgx/v5"
	"github.com/jackc/pgx/v5/stdlib"
	"github.com/pressly/goose/v3"
	"github.com/pressly/goose/v3/lock"
)

// Every migration connection holds the Goose advisory lock from connect until close.
// pilot.sh reset holds the same lock transactionally across backup and schema reset.
// A replacement connection must acquire it too, rather than continuing after lock loss.
func lockMigrationSession(ctx context.Context, conn *pgx.Conn) error {
	var locked bool
	if err := conn.QueryRow(ctx, "SELECT pg_try_advisory_lock($1)", lock.DefaultLockID).Scan(&locked); err != nil {
		_ = conn.Close(ctx)
		return fmt.Errorf("acquire migration lock: %w", err)
	}
	if !locked {
		_ = conn.Close(ctx)
		return fmt.Errorf("migration lock is held for this database")
	}
	return nil
}

// runMigrations implements `api migrate`: it applies the goose migrations that the image ships in
// /app/migrations (MIGRATIONS_DIR overrides the directory). The indexer and the API share this schema.
func runMigrations(databaseURL string) error {
	dir := os.Getenv("MIGRATIONS_DIR")
	if dir == "" {
		dir = "/app/migrations"
	}
	config, err := pgx.ParseConfig(databaseURL)
	if err != nil {
		return fmt.Errorf("open database: %w", err)
	}
	if err := goose.SetDialect("pgx"); err != nil {
		return err
	}
	db := stdlib.OpenDB(*config, stdlib.OptionAfterConnect(lockMigrationSession))
	defer db.Close()
	// These are sequential SQL migrations. Use one session, including Goose's version
	// table initialization; all SQL goes through the same guarded connector.
	db.SetMaxOpenConns(1)
	db.SetMaxIdleConns(1)
	if err := db.PingContext(context.Background()); err != nil {
		return fmt.Errorf("open migration session: %w", err)
	}
	if err := goose.Up(db, dir); err != nil {
		return fmt.Errorf("apply migrations from %s: %w", dir, err)
	}
	return nil
}
