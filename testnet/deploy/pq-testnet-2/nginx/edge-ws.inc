# WebSocket proxying to the node, shared by /borsh and /json in edge.conf.
proxy_http_version 1.1;
proxy_set_header Upgrade $http_upgrade;
proxy_set_header Connection $edge_connection_upgrade;
proxy_set_header Host $host;
proxy_buffering off;
proxy_connect_timeout 5s;
# Wallet subscriptions can stay quiet for a long time; an idle connection is closed after this.
proxy_read_timeout 1h;
proxy_send_timeout 1h;
