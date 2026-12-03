FROM mariadb:11.4
# Dedicated disposable CI image with a real Galera 4 provider and rsync SST.
RUN set -eux; \
    apt-get -o Acquire::Retries=3 update; \
    DEBIAN_FRONTEND=noninteractive apt-get -o Acquire::Retries=3 install -y --no-install-recommends galera-4 rsync socat; \
    expected=/usr/lib/galera/libgalera_smm.so; \
    if [ ! -r "$expected" ]; then \
        lib="$(find /usr/lib -name libgalera_smm.so -type f -print -quit)"; \
        test -n "$lib"; \
        mkdir -p /usr/lib/galera; \
        test ! -e "$expected" && test ! -L "$expected"; \
        ln -s "$lib" "$expected"; \
    fi; \
    test -r "$expected"; \
    dpkg-query -W galera-4 rsync socat; \
    rm -rf /var/lib/apt/lists/*
