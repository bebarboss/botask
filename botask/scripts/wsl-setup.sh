#!/usr/bin/env bash
set -euo pipefail
export DEBIAN_FRONTEND=noninteractive

install -m 0755 -d /etc/apt/keyrings
curl -fsSL https://download.docker.com/linux/ubuntu/gpg -o /etc/apt/keyrings/docker.asc
chmod a+r /etc/apt/keyrings/docker.asc
# shellcheck source=/dev/null
. /etc/os-release
echo "deb [arch=$(dpkg --print-architecture) signed-by=/etc/apt/keyrings/docker.asc] https://download.docker.com/linux/ubuntu ${VERSION_CODENAME} stable" > /etc/apt/sources.list.d/docker.list
apt-get update -y
apt-get install -y docker-ce docker-ce-cli containerd.io docker-compose-plugin docker-buildx-plugin

if [ ! -f /etc/wsl.conf ] || ! grep -q 'systemd=true' /etc/wsl.conf 2>/dev/null; then
  printf '[boot]\nsystemd=true\n' > /etc/wsl.conf
fi

service docker start || true
sleep 2
docker version || true

if [ ! -x "$HOME/.bun/bin/bun" ]; then
  curl -fsSL https://bun.sh/install | bash
fi
export PATH="$HOME/.bun/bin:$PATH"
bun --version

if ! id -u botask >/dev/null 2>&1; then
  useradd -m -s /bin/bash -G docker,sudo botask
  echo 'botask ALL=(ALL) NOPASSWD:ALL' > /etc/sudoers.d/botask
  chmod 440 /etc/sudoers.d/botask
else
  usermod -aG docker,sudo botask || true
fi

su - botask -c 'curl -fsSL https://bun.sh/install | bash'
echo WSL_DOCKER_DONE
