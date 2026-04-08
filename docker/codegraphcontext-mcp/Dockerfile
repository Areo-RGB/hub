# CodeGraphContext MCP (stdio) with FalkorDB Lite — see https://codegraphcontext.github.io/CodeGraphContext/
# Embedded graph DB (no Neo4j). Persist /data for ~/.codegraphcontext (Falkor files + logs).
FROM python:3.12-slim-bookworm

RUN apt-get update \
  && apt-get install -y --no-install-recommends \
    build-essential \
    ca-certificates \
    curl \
    git \
    pkg-config \
  && rm -rf /var/lib/apt/lists/*

RUN pip install --no-cache-dir "codegraphcontext==0.3.1" "falkordblite"

ENV HOME=/data \
    CGC_RUNTIME_DB_TYPE=falkordb \
    DATABASE_TYPE=falkordb \
    DEFAULT_DATABASE=falkordb \
    FALKORDB_PATH=/data/.codegraphcontext/falkordb.db \
    FALKORDB_SOCKET_PATH=/data/.codegraphcontext/falkordb.sock \
    SSL_CERT_FILE=/etc/ssl/certs/ca-certificates.crt \
    INDEX_VARIABLES=true \
    ALLOW_DB_DELETION=false \
    DEBUG_LOGS=false \
    ENABLE_APP_LOGS=CRITICAL \
    MAX_FILE_SIZE_MB=10 \
    IGNORE_TEST_FILES=false \
    IGNORE_HIDDEN_FILES=true \
    ENABLE_AUTO_WATCH=false \
    COMPLEXITY_THRESHOLD=10 \
    MAX_DEPTH=unlimited \
    PARALLEL_WORKERS=4 \
    CACHE_ENABLED=true \
    IGNORE_DIRS=node_modules,venv,.venv,env,.env,dist,build,target,out,.git,.idea,.vscode,__pycache__ \
    INDEX_SOURCE=true \
    SCIP_INDEXER=false \
    SCIP_LANGUAGES=python,typescript,go,rust,java \
    SKIP_EXTERNAL_RESOLUTION=false

RUN mkdir -p /data/.codegraphcontext/logs /data/logs

ENV LOG_FILE_PATH=/data/.codegraphcontext/logs/cgc.log \
    DEBUG_LOG_PATH=/data/logs/mcp_debug.log

WORKDIR /repos/mcphub

ENTRYPOINT ["cgc", "mcp", "start"]
