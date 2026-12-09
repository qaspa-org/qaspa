.PHONY: build run test lint clean migrate migrate-down dev sqlc sqlc-verify

# Build
build:
	CGO_ENABLED=0 go build -ldflags="-w -s" -o bin/api ./cmd/api

# Run
run: build
	./bin/api

# Development with hot reload (requires air)
dev:
	air -c .air.toml

# Test
test:
	go test -v -race ./...

test-short:
	go test -v -short ./...

test-unit:
	go test -v -short -race ./...

test-integration:
	go test -v -run Integration ./...

test-coverage:
	go test -coverprofile=coverage.out ./...
	go tool cover -html=coverage.out -o coverage.html
	@echo "Coverage report: coverage.html"

test-bench:
	go test -bench=. -benchmem ./...

test-load:
	k6 run tests/load/api_load_test.js

test-load-docker:
	docker run --rm -i grafana/k6 run - < tests/load/api_load_test.js

# Lint (requires golangci-lint)
lint:
	golangci-lint run ./...

# Clean
clean:
	rm -rf bin/
	rm -f coverage.out coverage.html

# Migrations
migrate:
	goose -dir db/migrations postgres "$(DATABASE_URL)" up

migrate-down:
	goose -dir db/migrations postgres "$(DATABASE_URL)" down

migrate-status:
	goose -dir db/migrations postgres "$(DATABASE_URL)" status

migrate-create:
	@read -p "Migration name: " name; \
	goose -dir db/migrations create $$name sql

# Dependencies
deps:
	go mod download
	go mod tidy

# Docker
docker-build:
	docker build -t qaspa-rest-api .

docker-run:
	docker run -p 8080:8080 --env-file .env qaspa-rest-api

# SQLC
sqlc:
	sqlc generate

sqlc-verify:
	sqlc diff
