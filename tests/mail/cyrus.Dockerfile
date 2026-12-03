FROM ubuntu:24.04
ENV DEBIAN_FRONTEND=noninteractive
RUN printf '#!/bin/sh\nexit 101\n' > /usr/sbin/policy-rc.d && chmod 755 /usr/sbin/policy-rc.d \
 && apt-get update -qq && apt-get install -y --no-install-recommends cyrus-imapd sasl2-bin libsasl2-modules python3 procps \
 && rm -rf /var/lib/apt/lists/*
COPY scripts/mail/cyrus-cold.py /usr/local/bin/cyrus-cold.py
COPY tests/mail/cyrus-fixture.sh tests/mail/cyrus-imap-fixture.py /usr/local/bin/
