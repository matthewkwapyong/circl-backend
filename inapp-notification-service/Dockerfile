FROM rust:1.96.1-slim AS builder

WORKDIR /app

# Install build dependencies
RUN apt-get update && apt-get install -y \
    pkg-config \
    libssl-dev \
    && rm -rf /var/lib/apt/lists/*

# Copy workspace Cargo files
COPY Cargo.toml Cargo.lock ./

# Copy ALL service Cargo.toml files
# workspace requires all members to exist
COPY shared/Cargo.toml shared/
COPY auth-service/Cargo.toml auth-service/
COPY community-service/Cargo.toml community-service/
COPY subscription-service/Cargo.toml subscription-service/
COPY email-service/Cargo.toml email-service/
COPY inapp-notification-service/Cargo.toml inapp-notification-service/
COPY wallet-service/Cargo.toml wallet-service/
COPY api-gateway/Cargo.toml api-gateway/

# Create fake source files for ALL members
RUN mkdir -p shared/src && echo "" > shared/src/lib.rs
RUN mkdir -p auth-service/src && echo "fn main() {}" > auth-service/src/main.rs
RUN mkdir -p community-service/src && echo "fn main() {}" > community-service/src/main.rs
RUN mkdir -p subscription-service/src && echo "fn main() {}" > subscription-service/src/main.rs
RUN mkdir -p email-service/src && echo "fn main() {}" > email-service/src/main.rs
RUN mkdir -p inapp-notification-service/src && echo "fn main() {}" > inapp-notification-service/src/main.rs
RUN mkdir -p wallet-service/src && echo "fn main() {}" > wallet-service/src/main.rs
RUN mkdir -p api-gateway/src && echo "fn main() {}" > api-gateway/src/main.rs
# Build dependencies only (cached layer)
RUN cargo build --release -p inapp-notification-service 2>/dev/null || true
RUN rm -f inapp-notification-service/src/main.rs

# Copy real source
COPY shared/src shared/src
COPY inapp-notification-service/src inapp-notification-service/src

# Build real binary
RUN touch inapp-notification-service/src/main.rs && \
    cargo build --release -p inapp-notification-service

# Production image
FROM debian:bookworm-slim

RUN apt-get update && apt-get install -y \
    ca-certificates \
    libssl3 \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app

COPY --from=builder /app/target/release/inapp-notification-service .

EXPOSE 3004

CMD ["./inapp-notification-service"]