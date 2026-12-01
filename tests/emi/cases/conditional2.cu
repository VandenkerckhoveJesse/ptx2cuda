//{"kernel": "conditional", "grid": 1, "block": 2, "input": 4}

__global__ void conditional(unsigned x, unsigned* out) {
    if (x < 10)
        *out = x + 1;
    else
        *out = x * 2;
}

int main() {
    conditional<<<1, 1>>>();
    return 0;
}x