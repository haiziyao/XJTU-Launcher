# Included in both HTTPS servers. Keep the website URL and the updater independent.
location = /android/XJTU-Launcher-0.1.0-preview.3-arm64.apk {
    proxy_set_header Range $http_range;
    proxy_set_header X-Original-Method $request_method;
    limit_req zone=xjtu_download burst=60 nodelay;
    limit_conn xjtu_download_conn 50;
    limit_req_status 429;
    limit_conn_status 429;
    proxy_pass http://127.0.0.1:8787/download/v0.1.0/XJTU-Launcher-0.1.0-preview.3-arm64.apk;
    proxy_http_version 1.1;
    proxy_set_header Host $host;
    proxy_set_header X-Real-IP $remote_addr;
    proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
    proxy_read_timeout 30s;
}

location = /olympus/Charon-0.1.1-arm64.apk {
    proxy_set_header Range $http_range;
    proxy_set_header X-Original-Method $request_method;
    limit_req zone=xjtu_download burst=60 nodelay;
    limit_conn xjtu_download_conn 50;
    limit_req_status 429;
    limit_conn_status 429;
    proxy_pass http://127.0.0.1:8787/download/v0.1.1/Charon-0.1.1-arm64.apk;
    proxy_http_version 1.1;
    proxy_set_header Host $host;
    proxy_set_header X-Real-IP $remote_addr;
    proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
    proxy_read_timeout 30s;
}
