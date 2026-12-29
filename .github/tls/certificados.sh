#!/usr/bin/env bash
# Cria em $1 uma autoridade e um certificado de localhost assinado por ela.
set -euo pipefail
export MSYS_NO_PATHCONV=1 # no Git Bash, /CN=... não é um caminho
cd "$1"
openssl req -x509 -newkey rsa:2048 -nodes -days 2 -subj '/CN=Proxy de teste' \
  -addext basicConstraints=critical,CA:TRUE -addext keyUsage=critical,keyCertSign,cRLSign \
  -keyout ca.key -out ca.crt
openssl req -newkey rsa:2048 -nodes -subj '/CN=localhost' -keyout servidor.key -out servidor.csr
printf 'subjectAltName=DNS:localhost\nextendedKeyUsage=serverAuth\nbasicConstraints=CA:FALSE\n' > ext.txt
openssl x509 -req -in servidor.csr -CA ca.crt -CAkey ca.key -CAcreateserial -days 2 -extfile ext.txt -out servidor.crt
