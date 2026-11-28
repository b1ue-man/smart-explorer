: Smart Explorer checked se start, a root copy compared by SHA-256
# Runs as root under pkexec or sudo -n (checked_start.rs). $1 is the se
# program to copy, $2 its expected SHA-256, the rest the arguments after
# `se elevated`. Only a root-owned copy runs, and only when its SHA-256 is
# the expected one; the file the caller named is never started itself.
# Nothing is written to standard output and standard input is not read, so
# both stay the helper's frame channel. Exit 120: the SHA-256 differs;
# 121: no directory could hold a runnable copy; 122: sha256sum is missing.
p=${PATH-}
PATH=/usr/sbin:/usr/bin:/sbin:/bin
export PATH
umask 077
src=$1
want=$2
shift 2
command -v sha256sum >/dev/null 2>&1 || {
  echo "se elevated: sha256sum is missing, so the copy of se cannot be checked; nothing ran as root" >&2
  exit 122
}
for base in /tmp /var/tmp /root; do
  # Root-owned, and sticky or writable by nobody else, so no other account
  # can move the copy's directory.
  case $(stat -L -c %u:%a -- "$base" 2>/dev/null) in
  0:[1357]??? | 0:?[0145][0145] | 0:[246]?[0145][0145]) ;;
  *) continue ;;
  esac
  d=$(mktemp -d "$base/se-elevate.XXXXXXXX" 2>/dev/null) || continue
  # The probe finds a directory whose file system forbids programs (noexec).
  if chmod 700 "$d" &&
    printf '#!/bin/sh\nexit 0\n' >"$d/probe" &&
    chmod 700 "$d/probe" &&
    "$d/probe" </dev/null >/dev/null 2>&1 &&
    rm -f -- "$d/probe" &&
    cp -- "$src" "$d/se" 2>/dev/null &&
    chmod 700 "$d/se"; then
    got=$(sha256sum <"$d/se")
    got=${got%% *}
    if [ "$got" != "$want" ]; then
      rm -rf -- "$d"
      echo "se elevated: $src is not the program that asked for root (its SHA-256 differs); nothing ran as root" >&2
      exit 120
    fi
    PATH=$p
    exec "$d/se" elevated "$@"
  fi
  rm -rf -- "$d"
done
echo "se elevated: no root-owned directory (/tmp, /var/tmp, /root) could hold a runnable checked copy of $src; nothing ran as root" >&2
exit 121
