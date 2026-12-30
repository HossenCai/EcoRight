# EcoRight API runtime image.
#
# This image contains ONLY the operating-system runtime (CA certificates, curl
# for the health check, a non-root user). The application binary, rules and
# admin UI are bind-mounted from ./app at run time, so a backend change never
# requires rebuilding this image.
#
# Rebuild it only when this file changes:
#     docker compose build api

FROM debian:bookworm-slim

RUN apt-get update \
 && apt-get install -y --no-install-recommends \
        ca-certificates \
        curl \
        tzdata \
 && rm -rf /var/lib/apt/lists/* \
 && useradd --create-home --uid 1000 --shell /usr/sbin/nologin ecoright \
 && mkdir -p /opt/ecoright \
 && chown ecoright:ecoright /opt/ecoright

ENV TZ=Asia/Singapore \
    ECORIGHT_DATA_DIR=/opt/ecoright/data

WORKDIR /opt/ecoright

COPY deploy/pi/entrypoint.sh /usr/local/bin/entrypoint.sh
COPY LICENSE-MIT LICENSE-APACHE LICENSE-CONTENT TRADEMARKS.md THIRD_PARTY_NOTICES.md /usr/share/licenses/ecoright/
RUN chmod 0755 /usr/local/bin/entrypoint.sh

USER ecoright

EXPOSE 3006

HEALTHCHECK --interval=30s --timeout=5s --start-period=15s --retries=3 \
    CMD curl -fsS http://127.0.0.1:3006/health || exit 1

ENTRYPOINT ["/usr/local/bin/entrypoint.sh"]
