__device__ unsigned int g;

__global__ void math() {
    unsigned int sum = threadIdx.x + threadIdx.y;
    unsigned int difference = sum - threadIdx.z;
    unsigned int product = difference * 3u;
    g = product;
}