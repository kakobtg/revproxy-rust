# RevProxy Demo Guide

This guide provides a step-by-step walkthrough for setting up and testing the `RevProxy` load balancer with dummy backend servers.

## Prerequisites

- The Rust toolchain (`cargo`)
- Python 3
- `openssl` for generating certificates

## Step 1: Generate a Self-Signed TLS Certificate

The proxy is configured to use TLS. For local testing, you can generate a self-signed certificate and a private key. Run this command in the project's root directory:

```bash
openssl req -x509 -newkey rsa:2048 -nodes \
  -keyout key.pem -out cert.pem -days 365 \
  -subj "/C=US/ST=California/L=SanFrancisco/O=MyOrg/OU=MyUnit/CN=localhost"
```

This will create `cert.pem` and `key.pem` in the project directory.

## Step 2: Create the Configuration File

Create a `config.yaml` file in the project root. This file tells the control plane how to configure the proxy, including the load balancing strategy and the list of backend servers.

```yaml
# config.yaml
server:
  host: "127.0.0.1"
  port: 8443
tls:
  cert_path: "cert.pem"
  key_path: "key.pem"
  min_version: "tls1.2"
  cipher_suites: []
load_balancer:
  strategy: "round_robin"
  health_check_interval_secs: 5
  health_check_path: "/health"
backends:
  - id: "server1"
    host: "127.0.0.1"
    port: 8081
    weight: 1
  - id: "server2"
    host: "127.0.0.1"
    port: 8082
    weight: 1
  - id: "server3"
    host: "127.0.0.1"
    port: 8083
    weight: 1
```

## Step 3: Run the Backend Servers

You will need several separate terminal windows. In three of them, start an instance of the dummy backend server, each on a different port as defined in `config.yaml`.

```bash
# In Terminal 1
python3 dummy_server.py 8081

# In Terminal 2
python3 dummy_server.py 8082

# In Terminal 3
python3 dummy_server.py 8083
```

## Step 4: Run the Control Plane and Proxy

In a fourth terminal, start the control plane. It will load `config.yaml` and serve it to the proxy.

```bash
cargo run --bin control_plane
```

In a fifth terminal, start the main reverse proxy. It will fetch its configuration from the control plane and begin listening for traffic.

```bash
cargo run --bin revproxy
```

## Step 5: Test the Load Balancer

Send requests to the proxy's address (`https://127.0.0.1:8443`) using `curl`. The `-k` flag is needed to trust the self-signed certificate.

```bash
curl -k https://127.0.0.1:8443
``

----------------------------------- Helper
