#!/bin/bash
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Makes trackers.txt again from the newest EasyList and EasyPrivacy.
set -euo pipefail
cd "$(dirname "$0")"

get() { curl --fail --silent --show-error --proto '=https' "https://easylist.to/easylist/$1"; }
ads=$(get easylist.txt)
privacy=$(get easyprivacy.txt)

# Only rules for a whole host, like ||tracker.example^. Rules with a path or with other
# conditions stay out, because a block on the whole host would break sites. The third form
# is how the lists name Google Analytics.
hosts=$(printf '%s\n%s\n' "$ads" "$privacy" |
  sed -nE 's/^\|\|([a-z0-9._-]+)\^(\$third-party|\$script,third-party,xmlhttprequest)?$/\1/p' |
  LC_ALL=C sort -u)
count=$(wc -l <<<"$hosts" | tr -d ' ')
# WebKit takes no more than 150,000 rules.
if [ "$count" -lt 50000 ] || [ "$count" -gt 150000 ]; then
  echo "$count hosts cannot be right. trackers.txt stays as it is." >&2
  exit 1
fi

version() { sed -n '/^! Version: /{s///p;q;}' <<<"$1"; }
cat >trackers.txt <<END
# $count hosts of trackers and advertisers, made by lists/update.sh.
# This is a changed copy of EasyList (version $(version "$ads")) and EasyPrivacy (version
# $(version "$privacy")) by their authors, https://easylist.to: only host names are left.
# License: GNU GPL 3 or later, or Creative Commons BY-SA 3.0 or later.
$hosts
END
echo "$count hosts"
