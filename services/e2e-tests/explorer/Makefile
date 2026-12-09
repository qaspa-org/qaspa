.PHONY: up down test test-only logs logs-filler logs-api clean install testnet-up testnet-down

COMPOSE_FILE = docker-compose.e2e.yml
TESTNET_DIR = ../../../testnet

# Install Python dependencies
install:
	pip install -r requirements.txt

# Start testnet only (if not already running)
testnet-up:
	@echo "Starting testnet..."
	cd $(TESTNET_DIR) && make up-dag

# Stop testnet
testnet-down:
	cd $(TESTNET_DIR) && make down

# Start E2E services (assumes testnet is already running)
up:
	@echo "Checking if testnet is running..."
	@docker ps | grep -q qaspa_seed || (echo "Testnet not running. Start with: make testnet-up" && exit 1)
	@echo "Starting E2E services (db-filler, rest-api)..."
	docker compose -f $(COMPOSE_FILE) up -d --build
	@echo "Waiting for the index to be ready (/ready: database, schema, index progress, freshness)..."
	python3 helpers/wait_ready.py http://localhost:8080 300
	@echo "E2E environment ready!"
	@echo "REST API: http://localhost:8080"
	@echo "Testnet Controller: http://localhost:8081"

# Stop E2E services only
down:
	docker compose -f $(COMPOSE_FILE) down -v

# Run full test cycle (assumes testnet is running)
test: up
	pytest -v --tb=short tests/ || ($(MAKE) down && exit 1)
	$(MAKE) down

# Run tests only (assumes environment is already up; fails unless the index is ready)
test-only:
	python3 helpers/wait_ready.py http://localhost:8080 60
	pytest -v --tb=short tests/

# Run specific test file
test-file:
	pytest -v --tb=short tests/$(FILE)

# Run tests with markers
test-e2e:
	pytest -v --tb=short -m e2e tests/

test-slow:
	pytest -v --tb=short -m slow tests/

# Show logs
logs:
	docker compose -f $(COMPOSE_FILE) logs -f

logs-filler:
	docker compose -f $(COMPOSE_FILE) logs -f db-filler

logs-api:
	docker compose -f $(COMPOSE_FILE) logs -f rest-api

# Stop E2E services
clean:
	docker compose -f $(COMPOSE_FILE) down -v --remove-orphans

# Full cleanup including testnet
clean-all: clean
	cd $(TESTNET_DIR) && make clean-all

# Check service status
status:
	@echo "E2E services:"
	docker compose -f $(COMPOSE_FILE) ps
	@echo ""
	@echo "Testnet services:"
	docker ps --format "table {{.Names}}\t{{.Status}}" | grep qaspa

# Health check
health:
	@echo "Checking REST API..."
	@curl -s http://localhost:8080/ping && echo "" || echo "REST API not responding"
	@echo "Checking Testnet Controller..."
	@curl -s http://localhost:8081/health || echo "Controller not responding"
