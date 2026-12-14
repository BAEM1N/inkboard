#!/bin/sh
# 한 번만: 이 Mac 전용 코드 서명 인증서("Inkboard Local")를 로그인 키체인에 만든다.
# 임시 서명(ad-hoc)은 빌드할 때마다 macOS가 다른 앱으로 보아 화면 기록·손쉬운 사용 권한이 풀린다.
# 같은 인증서로 서명하면 다시 빌드해도 권한이 유지된다. (배포용 서명이 아니다)
set -eu
NAME="Inkboard Local"
if security find-identity -v -p codesigning | grep -q "$NAME"; then echo "이미 있음: $NAME"; exit 0; fi
T=$(mktemp -d)
cat > "$T/cfg" <<CFG
[req]
distinguished_name = dn
x509_extensions = ext
prompt = no
[dn]
CN = $NAME
[ext]
basicConstraints = critical,CA:false
keyUsage = critical,digitalSignature
extendedKeyUsage = critical,codeSigning
CFG
openssl req -x509 -newkey rsa:2048 -nodes -days 3650 -config "$T/cfg" -keyout "$T/key.pem" -out "$T/cert.pem" 2>/dev/null
openssl pkcs12 -export -legacy -inkey "$T/key.pem" -in "$T/cert.pem" -out "$T/id.p12" -passout pass:inkboard 2>/dev/null \
  || openssl pkcs12 -export -inkey "$T/key.pem" -in "$T/cert.pem" -out "$T/id.p12" -passout pass:inkboard
security import "$T/id.p12" -k ~/Library/Keychains/login.keychain-db -P inkboard -T /usr/bin/codesign
security add-trusted-cert -p codeSign -k ~/Library/Keychains/login.keychain-db "$T/cert.pem" || true
rm -rf "$T"
security find-identity -p codesigning | grep "$NAME"
