#!/bin/sh
# Creates the self-signed code-signing identity "Pray1st Code Signing" in the login keychain
# (user decision: "Buat sertifikat pribadi"). A stable identity keeps the app's designated
# requirement the same across builds, so macOS keeps its location/notification answers.
# Not trusted system-wide and not a Developer ID: Gatekeeper still asks on other Macs.
# The key material only exists in a temporary folder that is deleted on exit.
# Remove the identity: security delete-identity -c "Pray1st Code Signing"
set -eu
NAME="Pray1st Code Signing"
if security find-certificate -c "$NAME" >/dev/null 2>&1; then
  echo "\"$NAME\" already exists"; exit 0
fi
T=$(mktemp -d)
trap 'rm -rf "$T"' EXIT
cat > "$T/req.cnf" <<CNF
[req]
distinguished_name = dn
x509_extensions = ext
prompt = no
[dn]
CN = $NAME
[ext]
basicConstraints = critical, CA:false
keyUsage = critical, digitalSignature
extendedKeyUsage = critical, codeSigning
CNF
# /usr/bin/openssl (LibreSSL) writes a PKCS#12 that `security import` accepts.
/usr/bin/openssl req -x509 -newkey rsa:2048 -nodes -days 3650 -config "$T/req.cnf" \
  -keyout "$T/key.pem" -out "$T/cert.pem" 2>/dev/null
PASS=$(/usr/bin/openssl rand -hex 16)
/usr/bin/openssl pkcs12 -export -inkey "$T/key.pem" -in "$T/cert.pem" -name "$NAME" \
  -out "$T/id.p12" -passout "pass:$PASS"
# -T: codesign may use the key without a keychain prompt.
security import "$T/id.p12" -k "$HOME/Library/Keychains/login.keychain-db" -P "$PASS" \
  -T /usr/bin/codesign
echo "created \"$NAME\""
