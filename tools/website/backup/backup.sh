# One copy a day into /backups, and the last 14 stay. It looks each hour, so that a server that was off for a while gets its copy too.
# `PGHOST`, `PGUSER`, `PGPASSWORD` and `PGDATABASE` say which database: docker-compose.yaml

trap 'exit 0' TERM INT
MOST=14
# They are large, and 14 copies of them would fill the disk. Whoever has sent in a recording still has the file, and a film can be made anew.
# A contest goes on with the simulation of today after such a copy is brought back: server/frozen.ts
LEFT_OUT="--exclude-table-data=recording --exclude-table-data=recording_part --exclude-table-data=film --exclude-table-data=film_part --exclude-table-data=frozen_file --exclude-table-data=frozen_part"
# Nobody else reads them. The website only sees their names and how large they are
umask 077

while true; do
  # Not before the website has made its tables. In the background, so that the container stops at once
  until [ -n "$(psql --no-align --tuples-only --command "select to_regclass('kept')" 2>/dev/null)" ]; do sleep 5 & wait $!; done
  file="/backups/$(date +%Y-%m-%d).dump"
  if [ ! -e "$file" ]; then
    # Only a copy that is complete gets its name, and only then may an old one go
    if pg_dump --format=custom $LEFT_OUT --file="$file.new" && mv "$file.new" "$file"; then
      echo "Copied the database to $file."
      ls -1 /backups | grep '\.dump$' | sort -r | tail -n +$((MOST + 1)) | while read -r old; do rm "/backups/$old"; done
    else
      echo "The database could not be copied. The next try is in an hour." >&2
    fi
  fi
  sleep 3600 & wait $!
done
