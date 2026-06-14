#!/bin/bash
# Setup a test SSH server in Docker for E2E testing

set -e

CONTAINER_NAME="deployer-test-server"
SSH_PORT=2222

echo "Starting SSH test server..."

# Stop existing container if any
docker rm -f $CONTAINER_NAME 2>/dev/null || true

# Run a simple SSH server
docker run -d \
  --name $CONTAINER_NAME \
  -p $SSH_PORT:22 \
  -e SSH_ENABLE_ROOT=true \
  -e SSH_ENABLE_ROOT_PASSWORD_AUTH=true \
  ghcr.io/linuxserver/openssh-server:latest

echo "Waiting for SSH server to start..."
sleep 3

echo ""
echo "Test server ready!"
echo "  Host: 127.0.0.1"
echo "  Port: $SSH_PORT"
echo "  User: root"
echo ""
echo "Add to your test deploy.toml:"
echo ""
echo "[servers.test]"
echo "host = \"127.0.0.1\""
echo "port = $SSH_PORT"
echo "user = \"root\""
echo "deploy_path = \"/opt/test-app\""
echo "backup_path = \"/opt/test-app/backups\""
