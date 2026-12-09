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

# Expose port
EXPOSE 8081

# Health check
HEALTHCHECK --interval=30s --timeout=5s --start-period=5s --retries=3 \
    CMD python -c "import urllib.request; urllib.request.urlopen('http://localhost:8081/')" || exit 1

CMD ["gunicorn", "-b", "0.0.0.0:8081", "-w", "1", "-k", "uvicorn.workers.UvicornWorker", "main:app", "--timeout", "120"]
