# The rrtisan chart

[rrtisan](https://github.com/kanggu12/rrtisan) is a path planning simulator. This chart runs it on Kubernetes 1.25 or
newer, with Helm 3.14 or newer or Helm 4.

```bash
helm install rrtisan oci://ghcr.io/kanggu12/charts/rrtisan
kubectl port-forward service/rrtisan 8797:8797                   # and open http://localhost:8797
```

[Installing](https://github.com/kanggu12/rrtisan/blob/main/docs/install.md#on-kubernetes) goes on from here: with an
Ingress or a Gateway, from programs in the cluster, upgrades and removal.

It makes a Deployment with one pod and a Service. There is one pod because a page asks how far its run is, and only the
pod that runs it can answer. The pod runs as nobody in particular, without a volume, a writable file or access to the
cluster, and is allowed under the Pod Security Standard `restricted`.

## Values

| Value | Default | What it sets |
| :--- | :--- | :--- |
| `image.repository` | `ghcr.io/kanggu12/rrtisan` | The image. |
| `image.tag` | | The release. Empty is the one the chart came with. |
| `image.digest` | | `sha256:...` of the image, which wins over the tag. |
| `image.pullPolicy` | `IfNotPresent` | When the image is pulled. |
| `imagePullSecrets` | `[]` | For a registry that asks for a sign-in. |
| `nameOverride` | | In place of `rrtisan` in the names and labels. |
| `fullnameOverride` | | The whole name of everything the chart makes. |
| `names` | `[]` | More names under which rrtisan is reached. Those of the Service, the Ingress and the route are known. |
| `agents` | `false` | Serves AI agents at `/mcp`, and lets them see and change the open pages, which everybody then shares. |
| `service.type` | `ClusterIP` | Or `NodePort` or `LoadBalancer`. |
| `service.port` | `8797` | The port of the Service. |
| `service.nodePort` | | The port of the nodes. Empty lets Kubernetes choose. |
| `service.annotations` | `{}` | Such as those for a load balancer. |
| `ingress.enabled` | `false` | An Ingress for `ingress.hosts`. |
| `ingress.className` | | The controller. Empty is the default one of the cluster. |
| `ingress.annotations` | `{}` | Settings of the controller, such as how long a request may last. |
| `ingress.hosts` | `[]` | The names. |
| `ingress.tls` | `[]` | The certificates, as an Ingress has them. |
| `httpRoute.enabled` | `false` | A route of the Gateway API for `httpRoute.hostnames`. |
| `httpRoute.parentRefs` | `[]` | The Gateway, and its listener if it has several. |
| `httpRoute.hostnames` | `[]` | The names. |
| `httpRoute.annotations` | `{}` | Annotations of the route. |
| `httpRoute.requestTimeout` | `0s` | How long a request may last. `0s` is without an end, and empty leaves it to the Gateway. |
| `resources` | 100m and 128Mi requested | With `limits.cpu`, rrtisan starts as many threads as that allows. `nvidia.com/gpu: 1` under `limits` gives it a graphics card. |
| `runtimeClassName` | | Such as `nvidia`, on clusters whose nodes have that runtime beside the usual one. |
| `podAnnotations`, `podLabels` | `{}` | More of them on the pod. |
| `priorityClassName` | | The priority of the pod. |
| `nodeSelector`, `tolerations`, `affinity` | | Where the pod runs. |
| `podSecurityContext`, `securityContext` | user 65534, nothing allowed | The rights of the pod and of the container. |
