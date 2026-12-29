# mk.sh URLBASE : three-level throwaway chain, leaf names an issuer URL. Nothing is installed or trusted.
B=$1; R=$RANDOM$RANDOM; N="openssl req -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes"
openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes -keyout r.key -out r.pem -subj "/CN=Proof Root $R" -days 60 -addext "basicConstraints=critical,CA:TRUE" -addext "keyUsage=critical,keyCertSign,cRLSign" 2>/dev/null
$N -keyout i.key -out i.csr -subj "/CN=Proof Intermediate $R" 2>/dev/null
printf "basicConstraints=critical,CA:TRUE\nkeyUsage=critical,keyCertSign,cRLSign\nsubjectKeyIdentifier=hash\nauthorityKeyIdentifier=keyid\n" > ie
openssl x509 -req -in i.csr -CA r.pem -CAkey r.key -CAcreateserial -days 50 -extfile ie -out i.pem 2>/dev/null; openssl x509 -in i.pem -outform DER -out i.der
$N -keyout leaf.key -out l.csr -subj "/CN=127.0.0.1" 2>/dev/null
printf "subjectAltName=IP:127.0.0.1\nauthorityInfoAccess=caIssuers;URI:$B/issuer-$R.der\nextendedKeyUsage=serverAuth\nkeyUsage=critical,digitalSignature\nbasicConstraints=critical,CA:FALSE\nsubjectKeyIdentifier=hash\nauthorityKeyIdentifier=keyid\n" > le
openssl x509 -req -in l.csr -CA i.pem -CAkey i.key -CAcreateserial -days 40 -extfile le -out leaf.pem 2>/dev/null
