FROM alpine:3.22
COPY version.txt /version.txt
CMD ["sh", "-c", "echo \"web version $(cat /version.txt)\"; exec sleep infinity"]
