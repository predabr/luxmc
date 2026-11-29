FROM node:22-bookworm-slim
WORKDIR /app
ENV NODE_ENV=production
ENV PORT=3000
ENV DATA_DIR=/app/data
COPY package.json server.mjs ./
COPY website ./website
EXPOSE 3000
VOLUME ["/app/data"]
CMD ["node", "server.mjs"]
