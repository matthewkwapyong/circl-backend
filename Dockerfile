# ── Stage 1: Build all Cargo Workspace Binaries ──────────────────────────────
FROM rust:1.85-slim as builder

WORKDIR /app

# Install build dependencies
RUN apt-get update && apt-get install -y \
    pkg-config \
    libssl-dev \
    && rm -rf /var/lib/apt/lists/*

# Copy cargo configuration files
COPY Cargo.toml Cargo.lock ./

# Copy all source files
COPY shared shared
COPY api-gateway api-gateway
COPY auth-service auth-service
COPY community-service community-service
COPY subscription-service subscription-service
COPY email-service email-service
COPY inapp-notification-service inapp-notification-service
COPY wallet-service wallet-service

# Build all release binaries
RUN cargo build --release

# ── Stage 2: Minimal Runtime Container with Supervisord ──────────────────────
FROM debian:bookworm-slim

RUN apt-get update && apt-get install -y \
    ca-certificates \
    libssl3 \
    supervisor \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app

# Copy compiled binaries from builder
COPY --from=builder /app/target/release/api-gateway /app/
COPY --from=builder /app/target/release/auth-service /app/
COPY --from=builder /app/target/release/community-service /app/
COPY --from=builder /app/target/release/subscription-service /app/
COPY --from=builder /app/target/release/email-service /app/
COPY --from=builder /app/target/release/inapp-notification-service /app/
COPY --from=builder /app/target/release/wallet-service /app/

# Copy supervisor config
COPY supervisord.conf /etc/supervisor/conf.d/supervisord.conf

# Expose the API Gateway port
EXPOSE 7999

# Start supervisord to manage all processes
CMD ["/usr/bin/supervisord", "-c", "/etc/supervisor/conf.d/supervisord.conf"]
