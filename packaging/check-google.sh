#!/usr/bin/env bash
# Stops a release whose registration at Google Letter would not use. It never prints the values.
#
#   GOOGLE_CLIENT_ID=<id> GOOGLE_CLIENT_SECRET=<secret> packaging/check-google.sh
set -euo pipefail

id=${GOOGLE_CLIENT_ID:-}
secret=${GOOGLE_CLIENT_SECRET:-}

fail() {
  echo "::error::$1, see docs/domains/accounts.md#using-the-ids"
  exit 1
}

# What a copy brings along is dropped as in registrations.rs.
blank="[:space:]\"'\`"
has_id=$([[ $id =~ [^$blank] ]] && echo yes || echo no)
has_secret=$([[ $secret =~ [^$blank] ]] && echo yes || echo no)

if [ "$has_id$has_secret" = nono ]; then
  echo "::warning::no registration at Google is set, so Gmail will ask for an app password"
  exit
fi
[ "$has_id" = yes ] || fail "the variable LETTER_GOOGLE_CLIENT_ID is missing"
[ "$has_secret" = yes ] || fail "the secret LETTER_GOOGLE_CLIENT_SECRET is missing"

scheme='([Hh][Tt][Tt][Pp][Ss]?://)?'
whole="^[$blank]*$scheme[A-Za-z0-9._-]+\.apps\.googleusercontent\.com[$blank/]*\$"
[[ $id =~ $whole ]] || fail "LETTER_GOOGLE_CLIENT_ID is no client ID of Google"
