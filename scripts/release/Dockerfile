# rrtisan in an image: the program from the Linux archives of a release, and nothing else, as it needs nothing else.
# scripts/release/image.sh lays out the folder that this is built from.
#
#   docker run --rm -p 8797:8797 ghcr.io/kanggu12/rrtisan                       the pages, at http://localhost:8797
#   docker run --rm ghcr.io/kanggu12/rrtisan bench city                         any other command
#   docker run --rm -v "$PWD:/maps" ghcr.io/kanggu12/rrtisan run my.rrtmap      with maps of your own
FROM scratch
ARG TARGETARCH
COPY ${TARGETARCH}/ /
WORKDIR /maps
# Nobody in particular.
USER 65534:65534
EXPOSE 8797
ENTRYPOINT ["/rrtisan"]
# The way into a container is from outside of it.
CMD ["serve", "--no-open", "--listen", "0.0.0.0"]
