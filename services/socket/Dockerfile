FROM python:3.10-slim

WORKDIR /app

# Install Python dependencies
RUN apt-get update && apt-get install -y --no-install-recommends gcc libc6-dev libpq-dev \
    && rm -rf /var/lib/apt/lists/*

COPY requirements.txt .
RUN pip install --no-cache-dir --require-hashes -r requirements.txt

# Copy source
COPY . .

# Create non-root user
RUN groupadd -g 1000 socket && useradd -u 1000 -g socket socket
RUN chown -R socket:socket /app
USER socket

# gunicorn opens a management socket in the home directory by default; nothing here uses it
ENV GUNICORN_CMD_ARGS="--no-control-socket"

# Expose port
EXPOSE 8081

# Health check: /ready is 503 while the node's block subscription is down (the server keeps reconnecting by itself)
HEALTHCHECK --interval=30s --timeout=5s --start-period=5s --retries=3 \
    CMD python -c "import urllib.request; urllib.request.urlopen('http://localhost:8081/ready')" || exit 1

CMD ["gunicorn", "-b", "0.0.0.0:8081", "-w", "1", "-k", "uvicorn.workers.UvicornWorker", "main:app", "--timeout", "120"]
