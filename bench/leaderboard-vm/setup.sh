set -eux
# Runs inside the VM. Downloads the benchmark and pinned arm64 browsers into ~/lb.
mkdir -p ~/lb/dl && cd ~/lb
V=v24.22.3
curl -fsSL https://nodejs.org/dist/$V/node-$V-linux-arm64.tar.xz -o dl/node.tar.xz
curl -fsSL https://nodejs.org/dist/$V/SHASUMS256.txt | grep "node-$V-linux-arm64.tar.xz" | sed 's#node-#dl/node-#;s#dl/node-.*#dl/node.tar.xz#' | sha256sum -c -
mkdir -p node && tar xJf dl/node.tar.xz -C node --strip-components=1
export PATH=$HOME/lb/node/bin:$PATH
[ -d repo/.git ] || git clone -q https://github.com/Atharvsinh-codez/browser-benchmark repo
git -C repo checkout -q 8bdfc9f
cd repo
# No Chromium in this project: drop the packages that contain, download or drive it.
npm pkg delete dependencies.@sparticuz/chromium dependencies.agent-browser dependencies.puppeteer-core
rm -f package-lock.json && npm install --no-audit --no-fund
npm install --no-audit --no-fund --no-save @context-dot-dev/blood-browser-linux-arm64@0.1.1 @lightpanda/browser-linux-arm64@1.0.11
sudo apt-get update -qq
sudo apt-get install -y -qq xvfb xauth fonts-inter python3-pil unzip >/dev/null
node_modules/.bin/playwright install --with-deps firefox webkit
cd ~/lb
curl -fsSL https://github.com/h4ckf0r0day/obscura/releases/download/v0.2.9/obscura-aarch64-linux.tar.gz -o dl/ob.tgz; mkdir -p ob && tar xf dl/ob.tgz -C ob
curl -fsSL https://github.com/servo/servo/releases/download/v0.9.0/servo-aarch64-linux-gnu.tar.gz -o dl/servo.tgz; mkdir -p servo && tar xf dl/servo.tgz -C servo --strip-components=1
sha256sum dl/*; ls ob servo | head -40; ls ~/.cache/ms-playwright
# Point the launcher at the arm64 builds and keep the six engines we run.
cd ~/lb/repo
sed -i -e "s#^import shell from .*##" -e "s#^import puppeteer from .*##" -e "s#await shell.executablePath()#undefined#" \
 -e "s#blood-browser-linux-x64#blood-browser-linux-arm64#" -e "s#browser-linux-x64/lightpanda#browser-linux-arm64/lightpanda#" \
 -e "s#'/tmp/ob/obscura'#process.env.HOME+'/lb/ob/obscura'#" -e "s#'/tmp/servo/servoshell'#process.env.HOME+'/lb/servo/servoshell'#" \
 -e "s#^export const engines=.*#export const engines=['blood','panda','firefox','obscura','webkit','servo']#" engines.mjs
echo "Setup finished"
