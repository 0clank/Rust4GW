# Copies the database of the website once a day: docs/hosting.md. The same version as the database in docker-compose.yaml
FROM postgres:18-alpine
COPY backup.sh /backup.sh
# The volume gets its owner from this folder
RUN mkdir /backups && chown postgres:postgres /backups
USER postgres
ENTRYPOINT ["/bin/sh", "/backup.sh"]
