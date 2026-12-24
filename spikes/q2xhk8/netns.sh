#!/usr/bin/env bash
# Linux only (CI runner, passwordless sudo). A network namespace "cli" with two
# uplinks, each NAT'd with random ports:
#   vc1 = "Wi-Fi"     10.1.0.2 -> host -> internet
#   vc2 = "cellular"  10.2.0.2 -> host -> internet
#   netns.sh up | wifi-to-cell | cell-to-wifi | down
set -eu
case "$1" in
up)
  sudo ip netns add cli
  for i in 1 2; do
    sudo ip link add vh$i type veth peer name vc$i
    sudo ip link set vc$i netns cli
    sudo ip addr add 10.$i.0.1/24 dev vh$i
    sudo ip link set vh$i up
    sudo ip netns exec cli ip addr add 10.$i.0.2/24 dev vc$i
    sudo ip netns exec cli ip link set vc$i up
  done
  sudo ip netns exec cli ip link set lo up
  sudo ip netns exec cli ip route add default via 10.1.0.1 dev vc1
  sudo sysctl -qw net.ipv4.ip_forward=1
  EXT=$(ip route show default | awk '{print $5; exit}')
  for i in 1 2; do
    sudo iptables -t nat -A POSTROUTING -s 10.$i.0.0/24 -o "$EXT" -j MASQUERADE --random-fully
  done
  sudo iptables -I FORWARD -i vh+ -j ACCEPT
  sudo iptables -I FORWARD -o vh+ -j ACCEPT
  sudo mkdir -p /etc/netns/cli
  printf 'nameserver 1.1.1.1\nnameserver 8.8.8.8\n' | sudo tee /etc/netns/cli/resolv.conf >/dev/null
  ;;
# run inside the namespace (the probe's --at hook runs there as root)
wifi-to-cell)
  ip link set vc1 down
  ip route replace default via 10.2.0.1 dev vc2
  ;;
cell-to-wifi)
  ip link set vc1 up
  ip route replace default via 10.1.0.1 dev vc1
  ;;
down)
  sudo ip netns del cli 2>/dev/null || true
  for i in 1 2; do sudo ip link del vh$i 2>/dev/null || true; done
  ;;
esac
