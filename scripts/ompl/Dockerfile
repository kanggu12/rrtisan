# Compares planners of rrtisan with those of OMPL, on the same test of a line. From the folder of the repository:
#   tar c Cargo.toml Cargo.lock crates examples scripts/ompl | docker build -t rrtisan-ompl -f scripts/ompl/Dockerfile -
#   docker run --rm rrtisan-ompl rocks apex-rrt-star,AORRTC,EITstar 100,1000 16
FROM rust:1-slim-trixie AS build
RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates cmake g++ git libboost-filesystem-dev libboost-program-options-dev libboost-serialization-dev \
    libboost-system-dev libeigen3-dev make patch pkg-config
RUN git clone --depth 1 --branch 2.0.3 https://github.com/ompl/ompl /ompl
COPY scripts/ompl/eitstar.patch /
RUN patch -d /ompl -p1 < /eitstar.patch \
    && cmake -S /ompl -B /ompl/build -DCMAKE_BUILD_TYPE=Release -DOMPL_BUILD_VAMP=OFF -DOMPL_BUILD_PYTHON_BINDINGS=OFF \
        -DOMPL_BUILD_TESTS=OFF -DOMPL_BUILD_DEMOS=OFF -DOMPL_REGISTRATION=OFF -DCMAKE_INSTALL_PREFIX=/usr/local \
    && cmake --build /ompl/build -j8 --target install
COPY . /src
WORKDIR /src/scripts/ompl
RUN cargo build --release
RUN g++ -std=c++20 -O3 main.cpp -o /compare -isystem /usr/local/include/ompl-2.0 -isystem /usr/local/include \
        -isystem /usr/include/eigen3 target/release/librrtisan_shim.a -L/usr/local/lib -lompl -lpthread -ldl -lm \
    && ldconfig
ENTRYPOINT ["/compare"]
