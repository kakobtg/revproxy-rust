# Use the official Rust image as a builder.
# We use a recent, specific version for reproducible and secure builds.
FROM rust:1.79-slim-bookworm as builder

# Create a new, non-root user for security.
RUN useradd --user-group --create-home --shell /bin/false app

WORKDIR /app

# Optimize Docker cache by copying only dependency manifests first.
COPY Cargo.toml Cargo.lock ./

# Create a dummy project to build only the dependencies. This layer is cached
# and will not be rebuilt unless Cargo.toml or Cargo.lock changes.
RUN mkdir -p src/bin && echo "fn main() {}" > src/main.rs
RUN cargo build --release

# Now copy the rest of the source code.
COPY src ./src

# Build the actual application binaries in release mode for performance.
# This will use the cached dependency layers from the previous step.
RUN touch src/main.rs && cargo build --release --bin revproxy --bin control_plane

# Generate self-signed certificates for the demo.
RUN openssl req -x509 -newkey rsa:2048 -nodes \
  -keyout key.pem -out cert.pem -days 365 \
  -subj "/C=US/ST=California/L=SanFrancisco/O=MyOrg/OU=MyUnit/CN=localhost"

# --- Final Stage ---
# Use a minimal "distroless" image for the final container.
# This improves security by removing unnecessary tools and shells.
FROM gcr.io/distroless/cc-debian12

WORKDIR /app

# Copy the binaries, config, certificates, and startup script from the builder stage.
COPY --from=builder /app/target/release/revproxy .
COPY --from=builder /app/target/release/control_plane .
COPY config.yaml .
COPY --from=builder /app/cert.pem .
COPY --from=builder /app/key.pem .
COPY start.sh .
RUN chmod +x /app/start.sh

# Run the startup script.
CMD ["./start.sh"]