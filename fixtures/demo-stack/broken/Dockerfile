FROM alpine:3.22
ARG FAIL=1
RUN if [ "$FAIL" = "1" ]; then echo "this build is meant to fail" >&2; exit 1; fi
CMD ["sleep", "infinity"]
