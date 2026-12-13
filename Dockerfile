# Image tối giản: chỉ có một file thực thi tĩnh (không hệ điều hành, không shell).
# File thực thi được workflow release.yml đặt sẵn trong docker/bin/<amd64|arm64>/teleport.
FROM scratch
ARG TARGETARCH
COPY --chmod=0755 docker/bin/${TARGETARCH}/teleport /teleport
# Thư mục dữ liệu thuộc về user không phải root (65532), để volume mới tạo ghi được ngay.
COPY --chown=65532:65532 docker/data /data
USER 65532:65532
WORKDIR /data
EXPOSE 8080
VOLUME ["/data"]
ENTRYPOINT ["/teleport"]
CMD ["--dir", "/data"]
