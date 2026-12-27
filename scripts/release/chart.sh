#!/bin/sh
# Checks the Helm chart and packs it into dist/.
#   sh scripts/release/chart.sh          with helm, and with kubeconform where it is there
# With HELM="docker run ... alpine/helm:3.14.4" another Helm does the same.
set -eu
cd "$(dirname "$0")/../.."
chart=deploy/helm/rrtisan
version=$(sed -n 's/^version = "\(.*\)"/\1/p' crates/Cargo.toml)
helm=${HELM:-helm}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# The chart has the number of the program.
grep -qx "version: $version" $chart/Chart.yaml
grep -qx "appVersion: \"$version\"" $chart/Chart.yaml

# As it is, and with each of the values in ci: they use all that the templates know.
for values in values.yaml ci/ingress.yaml ci/gateway.yaml; do
  name=$(basename "$values" .yaml)
  $helm lint --strict --quiet $chart --values "$chart/$values"
  # From the oldest Kubernetes that the chart names to a new one. A route is of a kind that Kubernetes itself does not know.
  for kubernetes in 1.25.0 1.30.0 1.36.0; do
    $helm template rrtisan $chart --namespace lab --values "$chart/$values" --kube-version $kubernetes > "$work/$name.yaml"
    if command -v kubeconform > /dev/null; then
      kubeconform -strict -summary -kubernetes-version $kubernetes -skip HTTPRoute "$work/$name.yaml"
    fi
  done
done
grep -qF "image: \"ghcr.io/kanggu12/rrtisan:$version\"" "$work/values.yaml"
grep -qF -- '--name=rrtisan.lab.svc.cluster.local' "$work/values.yaml"
grep -qF -- '--name=plan.example.org' "$work/ingress.yaml"
grep -qF 'runtimeClassName: nvidia' "$work/ingress.yaml"
# Agents are let in only where the values say so.
grep -qF -- '--agents=false' "$work/values.yaml"
$helm template rrtisan $chart --set agents=true | grep -qF -- '--agents=true'

# What cannot work is refused, with the reason.
refused() {
  why=$1; shift
  if $helm template rrtisan $chart "$@" > "$work/out" 2>&1; then echo "the chart takes $*" >&2; exit 1; fi
  grep -q "$why" "$work/out" || { cat "$work/out" >&2; exit 1; }
}
refused "ingress.hosts" --set ingress.enabled=true
refused "httpRoute.parentRefs" --set httpRoute.enabled=true
refused "httpRoute.hostnames" --set httpRoute.enabled=true --set 'httpRoute.parentRefs[0].name=gateway'
refused "replicas" --set replicas=2

mkdir -p dist
$helm package $chart --destination "$work" > /dev/null
mv "$work/rrtisan-$version.tgz" "dist/rrtisan-$version-helm-chart.tgz"
echo "dist/rrtisan-$version-helm-chart.tgz"
