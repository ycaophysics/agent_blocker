# Override approval service.
#
# Runs anywhere that takes a Dockerfile (Fly.io, Railway, Render). It must be
# reachable over HTTPS so Sendblue can deliver inbound replies, and it must NOT
# run on the machine you are trying to lock: whoever controls this process can
# sign their own override approvals.

FROM python:3.12-slim

ENV PYTHONDONTWRITEBYTECODE=1 \
    PYTHONUNBUFFERED=1 \
    YSNC_SERVER_DB=/data/ysnc-server.db

WORKDIR /srv

COPY requirements.txt ./
RUN pip install --no-cache-dir -r requirements.txt

COPY app ./app

# Mount a volume here to keep pending override requests across deploys. Without
# one they are lost on restart; the desktop client notices and re-registers, so
# this is a convenience rather than a correctness requirement.
RUN mkdir -p /data
VOLUME ["/data"]

EXPOSE 8080

# Hosts inject $PORT; default to 8080 when they do not.
CMD ["sh", "-c", "uvicorn app.main:app --host 0.0.0.0 --port ${PORT:-8080}"]
