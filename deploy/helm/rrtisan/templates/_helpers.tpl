{{- define "rrtisan.name" -}}
{{- default .Chart.Name .Values.nameOverride | trunc 63 | trimSuffix "-" -}}
{{- end -}}

{{/* A release called rrtisan has everything under that name alone. */}}
{{- define "rrtisan.fullname" -}}
{{- if .Values.fullnameOverride -}}
{{- .Values.fullnameOverride | trunc 63 | trimSuffix "-" -}}
{{- else -}}
{{- $name := include "rrtisan.name" . -}}
{{- if contains $name .Release.Name -}}
{{- .Release.Name | trunc 63 | trimSuffix "-" -}}
{{- else -}}
{{- printf "%s-%s" .Release.Name $name | trunc 63 | trimSuffix "-" -}}
{{- end -}}
{{- end -}}
{{- end -}}

{{/* What the pod is found by. It has to stay the same for as long as the release is there. */}}
{{- define "rrtisan.selector" -}}
app.kubernetes.io/name: {{ include "rrtisan.name" . }}
app.kubernetes.io/instance: {{ .Release.Name }}
{{- end -}}

{{- define "rrtisan.labels" -}}
helm.sh/chart: {{ printf "%s-%s" .Chart.Name .Chart.Version | replace "+" "_" | trunc 63 | trimSuffix "-" }}
{{ include "rrtisan.selector" . }}
app.kubernetes.io/version: {{ .Values.image.tag | default .Chart.AppVersion | trunc 63 | quote }}
app.kubernetes.io/managed-by: {{ .Release.Service }}
{{- end -}}

{{- define "rrtisan.image" -}}
{{- if .Values.image.digest -}}
{{- printf "%s@%s" .Values.image.repository .Values.image.digest -}}
{{- else -}}
{{- printf "%s:%s" .Values.image.repository (.Values.image.tag | default .Chart.AppVersion) -}}
{{- end -}}
{{- end -}}

{{/* Every name under which rrtisan is asked, one per line: within the cluster, and from outside of it. */}}
{{- define "rrtisan.names" -}}
{{- $me := include "rrtisan.fullname" . -}}
{{- $ns := .Release.Namespace -}}
{{- $all := list $me (printf "%s.%s" $me $ns) (printf "%s.%s.svc" $me $ns) (printf "%s.%s.svc.cluster.local" $me $ns) -}}
{{- if .Values.ingress.enabled -}}{{- $all = concat $all .Values.ingress.hosts -}}{{- end -}}
{{- if .Values.httpRoute.enabled -}}{{- $all = concat $all .Values.httpRoute.hostnames -}}{{- end -}}
{{- concat $all .Values.names | uniq | join "\n" -}}
{{- end -}}
