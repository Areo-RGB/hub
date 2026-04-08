# GitNexus MCP stdio server for MCPHub / Cursor (Linux container).
# LadybugDB native addon needs glibc >= 2.38 (Bookworm is too old).
# Registry lives under HOME; bind-mount repos at fixed /repos/* paths and run
# `gitnexus analyze /repos/<name>` inside this image before `mcp`.
FROM ubuntu:24.04

ENV DEBIAN_FRONTEND=noninteractive

RUN apt-get update \
  && apt-get install -y --no-install-recommends ca-certificates curl git gnupg \
  && curl -fsSL https://deb.nodesource.com/setup_22.x | bash - \
  && apt-get install -y --no-install-recommends nodejs \
  && npm install -g gitnexus@1.4.8 \
  && apt-get clean \
  && rm -rf /var/lib/apt/lists/*

ENV HOME=/data
WORKDIR /data

ENTRYPOINT ["gitnexus"]
CMD ["mcp"]
