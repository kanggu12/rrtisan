#!/bin/sh
# Runs the Helm chart on a cluster as docs/install.md says to, with an image that the cluster has: installs it, plans a path
# through its Service, upgrades it, ends its pod, and removes it. It makes and deletes things, so it takes only a cluster made
# by kind, which the release workflow makes for it.
#   sh scripts/release/trychart.sh rrtisan:try
set -eu
cd "$(dirname "$0")/../.."
image=${1:?usage: trychart.sh IMAGE:TAG}
case $(kubectl config current-context) in
  kind-*) ;;
  *) echo "trychart.sh deletes what it makes, so it takes a cluster made by kind only" >&2; exit 2 ;;
esac
chart=deploy/helm/rrtisan
lab() { kubectl --namespace lab "$@"; }
fail() { echo "FAIL $*" >&2; lab describe pods >&2 || :; lab logs deployment/rrtisan >&2 || :; exit 1; }

# Under the strictest rules that Kubernetes has for pods.
kubectl create namespace lab
asking=
trap '[ -z "$asking" ] || kill "$asking" 2>/dev/null || :; rm -f answer.txt gaps.txt' EXIT
kubectl label namespace lab pod-security.kubernetes.io/enforce=restricted
# The image is in no registry yet. A port of the node leads curl through the Service.
set -- --set image.repository="${image%:*}" --set image.tag="${image##*:}" --set image.pullPolicy=Never --set service.type=NodePort --set service.nodePort=30797
helm install rrtisan $chart --namespace lab "$@" --wait --timeout 3m || fail "it does not start"
at=$(kubectl get nodes -o jsonpath='{.items[0].status.addresses[?(@.type=="InternalIP")].address}'):30797

# as NAME PATH [more of curl]: asks under that name.
as() { name=$1 path=$2; shift 2; curl -sS --connect-timeout 3 --retry 10 --retry-connrefused -o answer.txt -w '%{http_code}' -H "Host: $name" "http://$at$path" "$@"; }
is() { [ "$2" = "$3" ] || fail "$1: $2"; echo "ok   $1"; }
is "the pages, by the address" "$(as "$at" /)" 200
grep -q "<title>" answer.txt || fail "these are no pages"
run="{\"op\": \"run\", \"map\": $(cat examples/city.rrtmap), \"settings\": {\"planner\": \"apex-rrt-star\", \"samples\": 4000}}"
is "the API, by the name of the Service" "$(as rrtisan.lab /api -d "$run")" 200
grep -q '"ok": *true' answer.txt || fail "no path: $(head -c 300 answer.txt)"
is "a name that it was not told" "$(as plan.example.org /)" 403

# Somebody goes on asking meanwhile, and gets an answer every time.
(while :; do curl -s -o /dev/null --connect-timeout 1 --max-time 2 "http://$at/" || echo "no answer"; sleep 0.05; done) > gaps.txt &
asking=$!
helm upgrade rrtisan $chart --namespace lab "$@" --set ingress.enabled=true --set 'ingress.hosts[0]=plan.example.org' --wait --timeout 3m || fail "the upgrade does not start"
sleep 5
kill "$asking"
asking=
is "answers without a gap during an upgrade" "$(wc -l < gaps.txt | tr -d ' ')" 0
is "the name of the Ingress, after an upgrade" "$(as plan.example.org /)" 200
is "no pod was started again" "$(lab get pods -o jsonpath='{.items[*].status.containerStatuses[*].restartCount}' | tr ' ' '\n' | sort -u)" 0

# A pod ends when it is told to, and another one takes its place.
began=$(date +%s)
lab delete pod -l app.kubernetes.io/instance=rrtisan --wait
[ $(($(date +%s) - began)) -lt 15 ] || fail "the pod does not end by itself"
lab rollout status deployment/rrtisan --timeout 2m
is "the pages, from a new pod" "$(as "$at" /)" 200

helm uninstall rrtisan --namespace lab --wait
# Helm waits for what it has made, and not for the pods of that.
lab wait --for=delete pod -l app.kubernetes.io/instance=rrtisan --timeout 1m || fail "the pods stay"
is "what is left of it" "$(lab get deployments,services,ingresses,pods -l app.kubernetes.io/instance=rrtisan -o name)" ""
echo "the chart runs"
